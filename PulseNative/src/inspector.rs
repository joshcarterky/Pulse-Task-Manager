use super::*;
use windows_sys::Win32::System::WindowsProgramming::DRIVE_FIXED;
use windows_sys::Win32::{
    Security::{Cryptography::*, WinTrust::*},
    Storage::FileSystem::*,
};

pub struct Inspection {
    pub row: Row,
    pub result: String,
    pub scroll: usize,
    rx: Option<mpsc::Receiver<String>>,
}
impl Inspection {
    pub fn new(row: Row, scroll: usize) -> Self {
        let path = row.path.clone();
        let (tx, rx) = mpsc::channel();
        // A slow verification must not create an unbounded queue of workers.
        static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        use std::sync::atomic::Ordering;
        if BUSY.swap(true, Ordering::AcqRel) {
            return Self {
                row,
                scroll,
                result: "Another file check is running. Reopen to retry.".into(),
                rx: None,
            };
        }
        let pending = std::thread::Builder::new()
            .name("Pulse file check".into())
            .spawn(move || {
                let result = check(&path);
                BUSY.store(false, Ordering::Release);
                let _ = tx.send(result);
            })
            .is_ok();
        if !pending {
            BUSY.store(false, Ordering::Release);
        }
        Self {
            row,
            scroll,
            result: if pending {
                "Checking the file on disk…"
            } else {
                "Check unavailable"
            }
            .into(),
            rx: pending.then_some(rx),
        }
    }
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.rx else { return false };
        self.result = match rx.try_recv() {
            Ok(v) => v,
            Err(mpsc::TryRecvError::Empty) => return false,
            Err(_) => "Check unavailable".into(),
        };
        self.rx = None;
        true
    }
}

fn signer(state: HANDLE) -> Option<String> {
    unsafe {
        if state.is_null() {
            return None;
        }
        let data = WTHelperProvDataFromStateData(state);
        if data.is_null() {
            return None;
        }
        let s = WTHelperGetProvSignerFromChain(data, 0, 0, 0);
        if s.is_null() {
            return None;
        }
        let cert = WTHelperGetProvCertFromChain(s, 0);
        if cert.is_null() || (*cert).pCert.is_null() {
            return None;
        }
        let mut buf = [0u16; 512];
        let n = CertGetNameStringW(
            (*cert).pCert,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            null(),
            buf.as_mut_ptr(),
            512,
        ) as usize;
        (n > 1 && n < 512).then(|| String::from_utf16_lossy(&buf[..n - 1]))
    }
}
fn check(path: &str) -> String {
    let bytes = path.as_bytes();
    if bytes.len() < 4
        || !bytes[0].is_ascii_alphabetic()
        || &bytes[1..3] != b":\\"
        || path.contains('\0')
    {
        return "No local file available".into();
    }
    let file = wide(path);
    unsafe {
        if GetDriveTypeW(wide(&path[..3]).as_ptr()) != DRIVE_FIXED {
            return "Only local fixed drives are checked".into();
        }
        if !std::path::Path::new(path).is_file() {
            return "File unavailable".into();
        }
        let mut info = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: file.as_ptr(),
            ..zeroed()
        };
        let mut data = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut info },
            dwStateAction: WTD_STATEACTION_VERIFY,
            dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL | WTD_REVOCATION_CHECK_NONE,
            ..zeroed()
        };
        let mut policy = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let raw = (&mut data as *mut WINTRUST_DATA).cast();
        let code = WinVerifyTrust(INVALID_HANDLE_VALUE, &mut policy, raw);
        let result = match code {
            0 => format!(
                "Signature verified locally   ·   {}",
                signer(data.hWVTStateData).unwrap_or_else(|| "Publisher unavailable".into())
            ),
            TRUST_E_NOSIGNATURE => "No embedded signature found".into(),
            _ => format!("Could not verify signature   ·   0x{:08X}", code as u32),
        };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        WinVerifyTrust(
            INVALID_HANDLE_VALUE,
            &mut policy,
            (&mut data as *mut WINTRUST_DATA).cast(),
        );
        result
    }
}

#[test]
fn local_file_only() {
    assert_eq!(check(r"\\invalid\share\app.exe"), "No local file available");
    assert_eq!(check(""), "No local file available");
    assert_eq!(
        check(std::env::current_exe().unwrap().to_str().unwrap()),
        "No embedded signature found"
    );
}

#[test]
fn windows_publisher() {
    let path = std::env::var("SystemRoot").unwrap() + r"\System32\kernel32.dll";
    let status = check(&path);
    println!("{status}");
    assert!(status.starts_with("Signature verified locally") && status.contains("Microsoft"));
}

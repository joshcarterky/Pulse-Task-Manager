//! GitHub is transport only. Trust comes from the compiled P-256 public key.
use super::*;
use std::{ffi::c_void, io::Write, os::windows::fs::OpenOptionsExt};
use windows_sys::Win32::{Networking::WinHttp::*, Security::Cryptography::*};
const ROOT: &str = "/joshcarterky/Pulse-Task-Manager/releases";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
const PUBLIC: &[u8; 72] = include_bytes!("../release-public.blob");
const MAX: usize = 32 * 1024 * 1024;
type Checked<T> = Result<T, &'static str>;
const INVALID: &str = "Release signature or format is invalid.";
const FAILED: &str = "Cannot reach the release server. Try again.";
const CHANGED: &str = "Installer verification failed. Nothing was run.";
#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    hash: [u8; 32],
}
#[derive(Debug, Default)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    Latest,
    Available(Release),
    Downloading,
    Error(&'static str),
}
impl Status {
    pub fn text(&self) -> String {
        match self {
            Self::Idle => format!("Pulse {CURRENT}"),
            Self::Checking => "Checking GitHub for updates…".into(),
            Self::Latest => format!("Pulse {CURRENT} is up to date"),
            Self::Available(r) => format!("Pulse {} is available", r.version),
            Self::Downloading => "Downloading and verifying…".into(),
            Self::Error(e) => (*e).to_string(),
        }
    }
}
fn version(text: &str) -> Checked<[u32; 3]> {
    let mut v = [0; 3];
    let mut parts = text.split('.');
    for x in &mut v {
        let s = parts.next().ok_or(INVALID)?;
        *x = s.parse().map_err(|_| INVALID)?;
        if x.to_string() != s {
            return Err(INVALID);
        }
    }
    if parts.next().is_some() {
        return Err(INVALID);
    }
    Ok(v)
}
fn digest(data: &[u8]) -> Checked<[u8; 32]> {
    let mut out = [0; 32];
    if data.len() > MAX
        || unsafe {
            BCryptHash(
                BCRYPT_SHA256_ALG_HANDLE,
                null(),
                0,
                data.as_ptr(),
                data.len() as u32,
                out.as_mut_ptr(),
                32,
            )
        } != 0
    {
        return Err(CHANGED);
    }
    Ok(out)
}
fn parse(data: &[u8]) -> Checked<Release> {
    if !(65..=512).contains(&data.len()) {
        return Err(INVALID);
    }
    let (body, sig) = data.split_at(data.len() - 64);
    let hash = digest(body)?;
    unsafe {
        let mut key = null_mut();
        if BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            null_mut(),
            BCRYPT_ECCPUBLIC_BLOB,
            &mut key,
            PUBLIC.as_ptr(),
            72,
            0,
        ) != 0
        {
            return Err(INVALID);
        }
        let status = BCryptVerifySignature(key, null(), hash.as_ptr(), 32, sig.as_ptr(), 64, 0);
        BCryptDestroyKey(key);
        if status != 0 {
            return Err(INVALID);
        }
    }
    let msg = std::str::from_utf8(body).map_err(|_| INVALID)?;
    let mut lines = msg.split('\n');
    if lines.next() != Some("Pulse-Task-Manager-v1") {
        return Err(INVALID);
    }
    let v = lines.next().ok_or(INVALID)?;
    version(v)?;
    let hex = lines.next().ok_or(INVALID)?;
    if hex.len() != 64 || !hex.is_ascii() || lines.next() != Some("") || lines.next().is_some() {
        return Err(INVALID);
    }
    let mut hash = [0; 32];
    for (i, x) in hash.iter_mut().enumerate() {
        *x = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|_| INVALID)?
    }
    Ok(Release {
        version: v.into(),
        hash,
    })
}

struct Http(*mut c_void);
impl Http {
    fn new(p: *mut c_void) -> Checked<Self> {
        if p.is_null() {
            Err(FAILED)
        } else {
            Ok(Self(p))
        }
    }
}
impl Drop for Http {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn fetch(path: &str, limit: usize) -> Checked<Vec<u8>> {
    unsafe {
        let session = Http::new(WinHttpOpen(
            w!("Pulse-Task-Manager"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, 5000, 6000, 10000, 15000) == 0 {
            return Err(FAILED);
        }
        let server = Http::new(WinHttpConnect(session.0, w!("github.com"), 443, 0))?;
        let request = Http::new(WinHttpOpenRequest(
            server.0,
            w!("GET"),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
        ))?;
        for (option, value) in [
            (
                WINHTTP_OPTION_REDIRECT_POLICY,
                WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP,
            ),
            (
                WINHTTP_OPTION_AUTOLOGON_POLICY,
                WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH,
            ),
            (WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_COOKIES),
        ] {
            if WinHttpSetOption(request.0, option, std::ptr::from_ref(&value).cast(), 4) == 0 {
                return Err(FAILED);
            }
        }
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(request.0, null_mut()) == 0
        {
            return Err(FAILED);
        }
        let mut code = 0u32;
        let mut size = 4;
        if WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            std::ptr::from_mut(&mut code).cast(),
            &mut size,
            null_mut(),
        ) == 0
            || code != 200
        {
            return Err(FAILED);
        }
        let mut data = Vec::new();
        let mut buf = [0u8; 16384];
        let start = Instant::now();
        loop {
            let mut n = 0;
            if start.elapsed().as_secs() > 120
                || WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n)
                    == 0
            {
                return Err(FAILED);
            }
            if n == 0 {
                break;
            }
            if data.len() + n as usize > limit {
                return Err(INVALID);
            }
            data.extend_from_slice(&buf[..n as usize]);
        }
        Ok(data)
    }
}
fn latest() -> Checked<Release> {
    parse(&fetch(
        &format!("{ROOT}/latest/download/pulse-update.bin"),
        512,
    )?)
}
fn download(r: &Release) -> Checked<Vec<u8>> {
    let data = fetch(
        &format!(
            "{ROOT}/download/v{0}/Pulse-Task-Manager-{0}-Setup.exe",
            r.version
        ),
        MAX,
    )?;
    verify(r, &data)?;
    Ok(data)
}
fn verify(r: &Release, data: &[u8]) -> Checked<()> {
    if data.starts_with(b"MZ") && digest(data)? == r.hash {
        Ok(())
    } else {
        Err(CHANGED)
    }
}
pub fn verify_published() -> Checked<()> {
    let r = latest()?;
    if r.version != CURRENT {
        return Err(INVALID);
    }
    download(&r).map(|_| ())
}
pub fn check() -> Checked<Status> {
    let r = latest()?;
    Ok(if version(&r.version)? > version(CURRENT)? {
        Status::Available(r)
    } else {
        Status::Latest
    })
}
pub fn install(r: Release) -> Checked<()> {
    if version(&r.version)? <= version(CURRENT)? {
        return Err(INVALID);
    }
    let data = download(&r)?;
    let mut id = [0u8; 16];
    if unsafe {
        BCryptGenRandom(
            null_mut(),
            id.as_mut_ptr(),
            16,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return Err(CHANGED);
    }
    let folder = std::env::temp_dir().join(format!("Pulse-{:032x}", u128::from_le_bytes(id)));
    let path = folder.join("Pulse-Setup.exe");
    let io = "Could not stage the update. Check free space.";
    std::fs::create_dir(&folder).map_err(|_| io)?;
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(0)
        .open(&path)
        .map_err(|_| io)?;
    file.write_all(&data)
        .and_then(|_| file.sync_all())
        .map_err(|_| io)?;
    drop(file);
    drop(data);
    // Keep the verified file open without write/delete sharing through CreateProcess.
    let mut locked = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .map_err(|_| io)?;
    use std::io::Read;
    let mut bytes = Vec::new();
    (&mut locked)
        .take((MAX + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| io)?;
    verify(&r, &bytes)?;
    let setup = std::process::Command::new(&path)
        .current_dir(&folder)
        .args(["/SILENT", "/NORESTART", "/PULSEUPDATE=1"])
        .spawn()
        .map_err(|_| "Setup could not start.")?;
    // Pass activation permission only to the verified setup process. Windows
    // may decline if the user has already switched away during the download.
    unsafe { AllowSetForegroundWindow(setup.id()) };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_order() {
        assert!(version("0.10.0").unwrap() > version("0.9.8").unwrap());
        for bad in ["1.0", "v1.0.0", "01.2.3", "1.2.3/../abc", "1.2.3.4"] {
            assert!(version(bad).is_err())
        }
    }
    #[test]
    fn reject_tampering() {
        assert!(parse(&[0; 160]).is_err());
        let r = Release {
            version: "0.5.1".into(),
            hash: digest(b"MZtest").unwrap(),
        };
        assert!(verify(&r, b"MZtest").is_ok());
        assert!(verify(&r, b"MZTest").is_err());
    }
    #[test]
    #[ignore = "run after building and signing the release"]
    fn signed_artifact() {
        let mut manifest = std::fs::read("../release/pulse-update.bin").unwrap();
        let r = parse(&manifest).unwrap();
        assert_eq!(r.version, CURRENT);
        let setup =
            std::fs::read(format!("../release/Pulse-Task-Manager-{CURRENT}-Setup.exe")).unwrap();
        verify(&r, &setup).unwrap();
        manifest[5] ^= 1;
        assert!(parse(&manifest).is_err());
        manifest[5] ^= 1;
        *manifest.last_mut().unwrap() ^= 1;
        assert!(parse(&manifest).is_err());
    }
}

//! A saved session contains app names and totals, never paths or endpoints.
use super::*;
use std::{
    io::{Read, Write},
    path::PathBuf,
};
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
const LIMIT: u64 = 4_194_304;
const PROTECTION_ERROR: &str =
    "Pulse could not protect or read the saved session for this Windows account.";
// Bind saves to this Windows user. Never fall back to plaintext if protection fails.
fn protect(input: &[u8], encrypt: bool) -> Result<Vec<u8>, String> {
    if input.is_empty() || input.len() as u64 > LIMIT {
        return Err(PROTECTION_ERROR.into());
    }
    let data = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut out: CRYPT_INTEGER_BLOB = unsafe { zeroed() };
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &data,
                w!("Pulse app history"),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &data,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 || out.pbData.is_null() {
            return Err(PROTECTION_ERROR.into());
        }
        let result = if out.cbData == 0 || u64::from(out.cbData) > LIMIT {
            Err(PROTECTION_ERROR.into())
        } else {
            Ok(std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec())
        };
        LocalFree(out.pbData.cast());
        result
    }
}
fn location() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Desktop Foundry/Pulse Native/App history"))
        .ok_or_else(|| "Local app data unavailable".into())
}
pub fn save(m: &Model) -> Result<(), String> {
    let dir = location()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let protected = protect(encode(&m.totals).as_bytes(), true)?;
    let path = dir.join(format!("session-{}.dpapi", m.session_id));
    let tmp = path.with_extension("tmp");
    let mut file = std::fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    file.write_all(&protected).map_err(|e| e.to_string())?;
    file.sync_all().map_err(|e| e.to_string())?;
    drop(file);
    std::fs::rename(tmp, path).map_err(|e| e.to_string())
}
fn encode(totals: &HashMap<String, Usage>) -> String {
    use std::fmt::Write;
    let mut text = String::from("Pulse v1\n");
    for u in totals.values() {
        if u.name.contains(['\t', '\r', '\n']) {
            continue;
        }
        let _ = writeln!(
            &mut text,
            "{}\t{}\t{}\t{}\t{}\t{}",
            u.name,
            u.cpu,
            u.io,
            u.peak,
            u.bytes.map_or(String::new(), |b| b.to_string()),
            u.last
        );
    }
    text
}
fn merge(text: &str, out: &mut HashMap<String, Usage>) {
    let mut lines = text.lines();
    if lines.next() != Some("Pulse v1") {
        return;
    }
    for line in lines {
        let fields: Vec<_> = line.split('\t').collect();
        let [name, cpu, io, peak, bytes, time] = fields.as_slice() else {
            continue;
        };
        let (Ok(c), Ok(i), Ok(p)) = (cpu.parse::<f64>(), io.parse::<f64>(), peak.parse::<u64>())
        else {
            continue;
        };
        if !c.is_finite() || !i.is_finite() || name.len() > 1024 || time.len() > 10 {
            continue;
        }
        let u = out.entry(name.to_lowercase()).or_default();
        u.name = (*name).to_owned();
        u.cpu += c;
        u.io += i;
        u.peak = u.peak.max(p);
        if let Ok(b) = bytes.parse::<u64>() {
            u.bytes = Some(u.bytes.unwrap_or_default().saturating_add(b));
        }
        u.last = (*time).to_owned();
    }
}
pub fn load() -> Result<HashMap<String, Usage>, String> {
    let dir = location()?;
    if !dir.exists() {
        return Ok(Default::default());
    }
    let mut files = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().into_string().ok()?;
            let (stem, ext) = name.rsplit_once('.')?;
            if !matches!(ext, "tsv" | "dpapi") {
                return None;
            }
            stem.strip_prefix("session-")?.parse::<u128>().ok()?;
            let meta = f.metadata().ok()?;
            if !meta.is_file() || meta.len() > LIMIT {
                return None;
            }
            let modified = meta.modified().ok()?;
            (modified.elapsed().ok()?.as_secs() < 30 * 86400).then_some((modified, f.path()))
        })
        .collect::<Vec<_>>();
    files.sort();
    let mut out = HashMap::new();
    for (_, path) in files {
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > LIMIT {
            continue;
        }
        if path.extension().is_some_and(|e| e == "dpapi") {
            bytes = protect(&bytes, false)?;
        }
        let data = String::from_utf8(bytes).map_err(|_| PROTECTION_ERROR.to_string())?;
        if !data.starts_with("Pulse v1\n") {
            continue;
        }
        merge(&data, &mut out)
    }
    Ok(out)
}
#[test]
fn aggregate() {
    let mut totals = HashMap::new();
    totals.insert(
        "private/path".into(),
        Usage {
            name: "Example".into(),
            cpu: 1.2,
            bytes: Some(200),
            peak: 999,
            ..Default::default()
        },
    );
    let text = encode(&totals);
    assert!(!text.contains("private"));
    let mut out = HashMap::new();
    merge(&text, &mut out);
    merge(&text, &mut out);
    assert_eq!(out["example"].cpu, 2.4);
    assert_eq!(out["example"].bytes, Some(400));
    assert_eq!(out["example"].peak, 999);
}

pub fn id() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        * 4294967296
        + std::process::id() as u128
}

#[test]
fn private_session_round_trip() {
    let row = b"Pulse v1\nprivate-application-name\t1\t1\t1\t1\t12:01\n";
    let mut blob = protect(row, true).unwrap();
    assert!(!blob.windows(24).any(|w| w == b"private-application-name"));
    assert_eq!(protect(&blob, false).unwrap(), row);
    blob.truncate(blob.len() / 2);
    assert!(protect(&blob, false).is_err());
    assert!(protect(&[], false).is_err());
}

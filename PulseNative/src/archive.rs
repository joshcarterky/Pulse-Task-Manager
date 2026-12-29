//! A saved session contains app names and totals, never paths or endpoints.
use super::*;
use std::{
    io::{Read, Write},
    path::PathBuf,
};
fn location() -> Result<PathBuf, String> {
    std::env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Desktop Foundry/Pulse Native/App history"))
        .ok_or_else(|| "Local app data unavailable".into())
}
pub fn save(m: &Model) -> Result<(), String> {
    let dir = location()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("session-{}.tsv", m.session_id));
    let tmp = path.with_extension("tmp");
    let mut file = std::fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    file.write_all(encode(&m.totals).as_bytes())
        .map_err(|e| e.to_string())?;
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
            name.strip_prefix("session-")?
                .strip_suffix(".tsv")?
                .parse::<u128>()
                .ok()?;
            let meta = f.metadata().ok()?;
            if !meta.is_file() || meta.len() > 4_194_304 {
                return None;
            }
            let modified = meta.modified().ok()?;
            (modified.elapsed().ok()?.as_secs() < 30 * 86400).then_some((modified, f.path()))
        })
        .collect::<Vec<_>>();
    files.sort();
    let mut out = HashMap::new();
    for (_, path) in files {
        let mut data = String::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(4_194_304).read_to_string(&mut data))
            .map_err(|e| e.to_string())?;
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

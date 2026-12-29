use super::*;
use windows_sys::Win32::System::Registry::*;
pub fn impact(ms: u64, bytes: u64) -> &'static str {
    if ms > 1000 || bytes > 3 * 1024 * 1024 {
        "High"
    } else if ms >= 300 || bytes >= 300 * 1024 {
        "Medium"
    } else {
        "Low"
    }
}
// Only match a complete executable name or path. Never invoke a startup command.
pub fn estimate(cmd: &str, samples: &HashMap<String, (u64, u64)>) -> String {
    let c = cmd.trim_start().trim_start_matches('"').to_lowercase();
    let Some(i) = c.find(".exe") else {
        return "Not measured".into();
    };
    let path = &c[..i + 4];
    let value = if path.contains('\\') {
        samples.get(path)
    } else {
        None
    };
    value.map_or_else(
        || "Not measured".into(),
        |(ms, b)| format!("{} est.", impact(*ms, *b)),
    )
}
fn modified(mut bytes: [u8; 12], enabled: bool, now: u64) -> Option<[u8; 12]> {
    let code = match u32::from_le_bytes(bytes[..4].try_into().ok()?) {
        2 | 3 => 2,
        6 | 7 => 6,
        _ => return None,
    };
    bytes[0] = code + u8::from(!enabled);
    bytes[4..].copy_from_slice(&if enabled { 0u64 } else { now }.to_le_bytes());
    Some(bytes)
}
pub fn menu(h: HWND, row: &[String]) {
    if row.len() < 6 {
        return;
    }
    let enable = row[2] == "Disabled";
    let allowed = matches!(row[2].as_str(), "Enabled" | "Disabled" | "Listed");
    let action = if enable { "Enable" } else { "Disable" };
    unsafe {
        let p = CreatePopupMenu();
        let mut pt = zeroed();
        GetCursorPos(&mut pt);
        AppendMenuW(
            p,
            if allowed { MF_STRING } else { MF_GRAYED },
            1,
            wide(&format!("{action} at sign-in…")).as_ptr(),
        );
        AppendMenuW(p, MF_STRING, 2, w!("Details"));
        AppendMenuW(p, MF_STRING, 3, w!("Windows Startup Apps"));
        let choice = TrackPopupMenu(p, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
        DestroyMenu(p);
        match choice {
            2 => system::warning(h, &row[..5].join("\n")),
            3 => system::open(h, "ms-settings:startupapps", ""),
            1 if allowed => {
                if !system::confirm(
                    h,
                    &format!(
                        "{action} {} at sign-in?\n{}\n\nThis changes the Windows startup approval for this item.",
                        row[0], row[1]
                    ),
                ) {
                    return;
                }
                if !system::startups()
                    .iter()
                    .any(|r| r[0..3] == row[0..3] && r[3] == row[4] && r[4] == row[5])
                {
                    system::warning(h, "The startup entry changed. Refresh and try again.");
                    return;
                }
                if let Err(reason) = change(row, enable) {
                    system::warning(
                        h,
                        &format!(
                            "{reason}\nUse Windows Startup Apps if the item is managed by Windows."
                        ),
                    )
                }
            }
            _ => {}
        }
    }
}
fn change(row: &[String], enable: bool) -> Result<(), String> {
    let scope = match row[1].as_str() {
        "Current user" => HKEY_CURRENT_USER,
        "All users" => HKEY_LOCAL_MACHINE,
        _ => return Err("Unknown scope.".into()),
    };
    if !matches!(row[5].as_str(), "Run" | "Run32" | "StartupFolder") {
        return Err("Unsupported entry.".into());
    }
    let path = wide(&format!(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\{}",
        row[5]
    ));
    let name = wide(&row[0]);
    unsafe {
        let mut h = null_mut();
        let status = RegOpenKeyExW(
            scope,
            path.as_ptr(),
            0,
            KEY_QUERY_VALUE | KEY_SET_VALUE | KEY_WOW64_64KEY,
            &mut h,
        );
        if status != 0 {
            return Err(format!("Windows did not grant write access ({status})."));
        }
        let mut data = [0u8; 12];
        let mut len = 12;
        let code = RegGetValueW(
            h,
            null(),
            name.as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut len,
        );
        let valid = if code == ERROR_FILE_NOT_FOUND && row[2] == "Listed" {
            data[0] = 2;
            true
        } else {
            code == 0 && len == 12 && matches!(data[0], 3 | 7) == enable
        };
        let tick = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
            / 100
            + 116444736000000000;
        let result = if let Some(new) = modified(data, enable, tick as u64).filter(|_| valid) {
            RegSetValueExW(h, name.as_ptr(), 0, REG_BINARY, new.as_ptr(), 12)
        } else {
            ERROR_INVALID_DATA
        };
        RegCloseKey(h);
        if result != 0 {
            return Err(format!("No confirmed change (Windows error {result})."));
        }
        Ok(())
    }
}
#[test]
fn flags() {
    let mut data = [0; 12];
    data[0] = 6;
    let off = modified(data, false, 500).unwrap();
    assert_eq!(off[0], 7);
    assert_eq!(modified(off, true, 800), Some(data));
    assert!(modified([255; 12], false, 0).is_none());
}
#[test]
fn ratings() {
    assert_eq!(impact(299, 0), "Low");
    assert_eq!(impact(999, 0), "Medium");
    assert_eq!(impact(10, 4000000), "High");
    assert_eq!(estimate("unseen", &HashMap::new()), "Not measured");
}
fn user_sid() -> Option<String> {
    use windows_sys::Win32::{
        Security::{Authorization::ConvertSidToStringSidW, *},
        System::Threading::*,
    };
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut data = [0u64; 128];
        let mut needed = 0;
        let ok = GetTokenInformation(
            token,
            TokenUser,
            data.as_mut_ptr().cast(),
            size_of_val(&data) as u32,
            &mut needed,
        );
        CloseHandle(token);
        if ok == 0 {
            return None;
        }
        let mut sid = null_mut();
        let info = &*data.as_ptr().cast::<TOKEN_USER>();
        if ConvertSidToStringSidW(info.User.Sid, &mut sid) == 0 {
            return None;
        }
        let mut len = 0;
        while *sid.add(len) != 0 {
            len += 1
        }
        let val = String::from_utf16_lossy(std::slice::from_raw_parts(sid, len));
        LocalFree(sid.cast());
        Some(val)
    }
}
type Costs = HashMap<String, (u64, u64)>;
fn exe(cmd: &str) -> Option<String> {
    let cmd = cmd.trim_start().trim_start_matches('"').to_lowercase();
    let end = cmd.find(".exe")? + 4;
    let path = &cmd[..end];
    (path.contains('\\') && cmd[end..].starts_with([' ', '"', '\t'])
        || end == cmd.len() && path.contains('\\'))
    .then(|| path.into())
}
fn parse_log(xml: &str) -> Option<Costs> {
    let doc = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 100000,
        },
    )
    .ok()?;
    let mut costs = Costs::new();
    for proc in doc
        .root_element()
        .children()
        .filter(|p| p.has_tag_name("Process"))
    {
        let value = |tag: &str, units: &str| {
            proc.children()
                .find(|n| n.has_tag_name(tag) && n.attribute("Units") == Some(units))?
                .text()?
                .trim()
                .parse::<u64>()
                .ok()
        };
        let path = proc
            .children()
            .find(|n| n.has_tag_name("CommandLine"))
            .and_then(|n| n.text())
            .and_then(exe)
            .or_else(|| proc.attribute("Name").and_then(exe));
        if let (Some(path), Some(cpu), Some(io)) =
            (path, value("CpuUsage", "us"), value("DiskUsage", "bytes"))
        {
            let entry = costs.entry(path).or_default();
            entry.0 = entry.0.saturating_add(cpu);
            entry.1 = entry.1.saturating_add(io);
        }
    }
    for v in costs.values_mut() {
        v.0 = v.0.div_ceil(1000);
    }
    Some(costs)
}
pub fn measured() -> Option<Costs> {
    let sid = user_sid()?.to_lowercase() + "_startupinfo";
    let root = std::path::PathBuf::from(std::env::var_os("SystemRoot")?)
        .join(r"System32\WDI\LogFiles\StartupInfo");
    let (_, path) = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|f| {
            let name = f.file_name().to_string_lossy().to_lowercase();
            if !name.starts_with(&sid) || !name.ends_with(".xml") {
                return None;
            }
            let m = f.metadata().ok()?;
            if !m.is_file() || m.len() > 8_388_608 {
                return None;
            }
            Some((m.modified().ok()?, f.path()))
        })
        .max_by_key(|v| v.0)?;
    let bytes = std::fs::read(path).ok()?;
    let xml = if bytes.starts_with(&[255, 254]) || bytes.starts_with(&[60, 0]) {
        String::from_utf16(
            &bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| u16::from_le_bytes([p[0], p[1]]))
                .collect::<Vec<_>>(),
        )
        .ok()?
    } else {
        String::from_utf8(bytes).ok()?
    };
    parse_log(xml.trim_start_matches('\u{feff}'))
}
pub fn rating(cmd: &str, measured: Option<&Costs>, samples: &Costs) -> String {
    if let Some((ms, io)) = measured.and_then(|m| m.get(&exe(cmd)?)) {
        return format!("{} · log", impact(*ms, *io));
    }
    estimate(cmd, samples)
}
#[test]
fn sign_in_costs() {
    assert!(user_sid().unwrap().starts_with("S-"));
    let xml = r#"<StartupData><Process Name="foo.exe"><CommandLine><![CDATA["C:\Tools\foo.exe" --start]]></CommandLine><DiskUsage Units="bytes">512</DiskUsage><CpuUsage Units="us">500000</CpuUsage></Process></StartupData>"#;
    let data = parse_log(xml).unwrap();
    assert_eq!(
        rating(r"c:\tools\foo.exe", Some(&data), &Costs::new()),
        "Medium · log"
    );
    assert_eq!(
        rating(r"d:\tools\foo.exe", Some(&data), &Costs::new()),
        "Not measured"
    );
    assert!(parse_log(&xml.replace("us\"", "ms\"")).unwrap().is_empty());
    assert!(parse_log("<!DOCTYPE a [<!ENTITY b 'a'>]><a>&b;</a>").is_none());
}

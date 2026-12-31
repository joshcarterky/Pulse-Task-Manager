//! A standalone per-user desktop verb. No executable redirection or shell extensions.
use super::*;
use windows_sys::Win32::System::Registry::*;
#[cfg(not(test))]
use windows_sys::Win32::UI::Shell::*;

const CONFLICT: &str = "The desktop menu entry is unavailable or belongs to another installation. Pulse left it alone.";
const FAILURE: &str =
    "Windows could not update the Pulse desktop menu. Check your account permissions.";

#[cfg(not(test))]
fn path() -> String {
    r"Software\Classes\DesktopBackground\shell\Pulse Task Manager".into()
}
#[cfg(test)]
fn path() -> String {
    thread_local! { static TEST:String=format!(r"Software\PulseMenuFixture-{}-{:?}",archive::id(),std::thread::current().id()); }
    TEST.with(Clone::clone)
}

fn command() -> Result<Vec<u16>, &'static str> {
    let exe = std::env::current_exe().map_err(|_| FAILURE)?;
    let file = exe.to_str().ok_or(FAILURE)?;
    // Explorer expands percent placeholders in shell commands.
    if file.contains(['%', '"']) || file.encode_utf16().count() > 259 {
        return Err(FAILURE);
    }
    Ok(wide(&format!("\"{file}\" --pulse-desktop")))
}

fn key_counts(key: &[u16]) -> Result<Option<(u32, u32)>, &'static str> {
    unsafe {
        let mut h = null_mut();
        match RegOpenKeyExW(HKEY_CURRENT_USER, key.as_ptr(), 0, KEY_READ, &mut h) {
            ERROR_FILE_NOT_FOUND => return Ok(None),
            ERROR_SUCCESS => (),
            _ => return Err(CONFLICT),
        }
        let mut keys = 0;
        let mut values = 0;
        let result = RegQueryInfoKeyW(
            h,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut keys,
            null_mut(),
            null_mut(),
            &mut values,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        RegCloseKey(h);
        if result != 0 {
            return Err(CONFLICT);
        }
        Ok(Some((keys, values)))
    }
}

fn keys() -> (Vec<u16>, Vec<u16>) {
    let root = path();
    (wide(&root), wide(&format!(r"{root}\command")))
}

pub fn desktop() -> Result<bool, &'static str> {
    let (root, sub) = keys();
    match key_counts(&root)? {
        None => return Ok(false),
        Some((1, 0)) if key_counts(&sub)? == Some((0, 1)) => (),
        _ => return Err(CONFLICT),
    }
    let expected = command()?;
    let mut actual = vec![0u16; expected.len()];
    let mut len = size_of_val(actual.as_slice()) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            null(),
            RRF_RT_REG_SZ,
            null_mut(),
            actual.as_mut_ptr().cast(),
            &mut len,
        )
    };
    if status != 0 || actual != expected || len as usize != size_of_val(expected.as_slice()) {
        return Err(CONFLICT);
    }
    Ok(true)
}

fn remove_empty(key: &[u16]) -> Result<(), &'static str> {
    if key_counts(key)? == Some((0, 0))
        && unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, key.as_ptr()) } != 0
    {
        return Err(FAILURE);
    }
    Ok(())
}

pub fn set_desktop(on: bool) -> Result<(), &'static str> {
    if desktop()? == on {
        return Ok(());
    }
    let (root, sub) = keys();
    unsafe {
        if on {
            #[cfg(not(test))]
            if IsUserAnAdmin() != 0 {
                return Err("Open Pulse without administrator privileges to add the desktop menu.");
            }
            let cmd = command()?;
            let mut h = null_mut();
            let mut disposition = 0;
            if RegCreateKeyExW(
                HKEY_CURRENT_USER,
                root.as_ptr(),
                0,
                null(),
                0,
                KEY_WRITE,
                null(),
                &mut h,
                &mut disposition,
            ) != 0
            {
                return Err(FAILURE);
            }
            RegCloseKey(h);
            if disposition != REG_CREATED_NEW_KEY {
                return Err(CONFLICT);
            }
            if RegSetKeyValueW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                null(),
                REG_SZ,
                cmd.as_ptr().cast(),
                size_of_val(cmd.as_slice()) as u32,
            ) != 0
            {
                remove_empty(&sub)?;
                remove_empty(&root)?;
                return Err(FAILURE);
            }
        } else {
            if RegDeleteKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), null()) != 0 {
                return Err(FAILURE);
            }
            remove_empty(&sub)?;
            remove_empty(&root)?;
        }
        #[cfg(not(test))]
        SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null());
    }
    if desktop()? != on {
        return Err(FAILURE);
    }
    Ok(())
}

pub fn restore() -> Result<(), &'static str> {
    // Try both even if one of them has been changed by another installation.
    let hotkey = shortcut::change(false);
    let menu = set_desktop(false);
    hotkey.and(menu)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_round_trip() {
        assert_eq!(desktop(), Ok(false));
        set_desktop(true).unwrap();
        set_desktop(true).unwrap();
        assert_eq!(desktop(), Ok(true));
        let cmd = String::from_utf16(&command().unwrap()).unwrap();
        assert!(cmd.starts_with('"') && cmd.ends_with("\" --pulse-desktop\0"));
        set_desktop(false).unwrap();
        set_desktop(false).unwrap();
        assert_eq!(key_counts(&keys().0), Ok(None));
    }
    #[test]
    fn preserve_foreign_entry() {
        let (root, sub) = keys();
        let other = wide("another command");
        unsafe {
            assert_eq!(
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    sub.as_ptr(),
                    null(),
                    REG_SZ,
                    other.as_ptr().cast(),
                    size_of_val(other.as_slice()) as u32
                ),
                0
            );
            assert_eq!(set_desktop(true), Err(CONFLICT));
            assert_eq!(set_desktop(false), Err(CONFLICT));
            assert_eq!(key_counts(&sub), Ok(Some((0, 1))));
            assert_eq!(RegDeleteKeyW(HKEY_CURRENT_USER, sub.as_ptr()), 0);
            remove_empty(&root).unwrap();
        }
    }
}

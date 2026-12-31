use super::*;
use std::{cell::Cell, process::Command, time::Duration};
use windows_sys::Win32::{System::Registry::*, UI::Shell::IsUserAnAdmin};

#[cfg(not(test))]
fn run_key() -> *const u16 {
    w!(r"Software\Microsoft\Windows\CurrentVersion\Run")
}
#[cfg(test)]
fn run_key() -> *const u16 {
    static FIXTURE: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    FIXTURE
        .get_or_init(|| wide(&format!(r"Software\PulseShortcutFixture-{}", archive::id())))
        .as_ptr()
}
const NAME: *const u16 = w!("Pulse Task Manager Shortcut");
const CLASS: *const u16 = w!("PulseShortcutWindow.v1");
const SHOW: u32 = WM_APP + 31;
const ERROR: &str =
    "Pulse could not update the shortcut. Check Windows Startup apps and try again.";

fn command() -> Result<Vec<u16>, &'static str> {
    let path = std::env::current_exe().map_err(|_| ERROR)?;
    let file = path.to_str().ok_or(ERROR)?;
    let cmd = wide(&format!("\"{file}\" --pulse-shortcut"));
    if cmd.len() > 260 {
        return Err(ERROR);
    }
    Ok(cmd)
}

// Never replace a different installation's startup entry.
fn registered(cmd: &[u16]) -> Result<bool, &'static str> {
    let mut data = [0u16; 260];
    let mut len = size_of_val(&data) as u32;
    match unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            run_key(),
            NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut len,
        )
    } {
        ERROR_FILE_NOT_FOUND => Ok(false),
        ERROR_SUCCESS if len as usize == size_of_val(cmd) && &data[..cmd.len()] == cmd => Ok(true),
        _ => Err(ERROR),
    }
}
fn save(cmd: &[u16], on: bool) -> Result<(), &'static str> {
    if registered(cmd)? == on {
        return Ok(());
    }
    let status = unsafe {
        if on {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                run_key(),
                NAME,
                REG_SZ,
                cmd.as_ptr().cast(),
                size_of_val(cmd) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, run_key(), NAME)
        }
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(ERROR)
    }
}

pub fn enabled() -> bool {
    command().and_then(|v| registered(&v)).unwrap_or(false)
}
fn owned(h: HWND) -> bool {
    let mut pid = 0;
    !h.is_null()
        && unsafe { GetWindowThreadProcessId(h, &mut pid) != 0 }
        && meter::same_executable(pid)
}
pub fn status() -> Result<(bool, bool), &'static str> {
    let configured = registered(&command()?)?;
    let h = helper();
    if !h.is_null() && !owned(h) {
        return Err("A different Pulse shortcut helper is running.");
    }
    Ok((configured, !h.is_null()))
}
#[cfg(test)]
fn helper() -> HWND {
    null_mut()
}
#[cfg(not(test))]
fn helper() -> HWND {
    unsafe { FindWindowW(CLASS, null()) }
}

pub fn change(on: bool) -> Result<(), &'static str> {
    let cmd = command()?;
    if on && unsafe { IsUserAnAdmin() != 0 } {
        return Err("Open Pulse without administrator privileges to enable the shortcut.");
    }
    let exists = registered(&cmd)?;
    unsafe {
        if !on {
            save(&cmd, false)?;
            let h = helper();
            if !h.is_null() {
                if !owned(h) {
                    return Err("Another shortcut helper is running. Pulse left it alone.");
                }
                PostMessageW(h, WM_CLOSE, 0, 0);
                for _ in 0..50 {
                    if helper().is_null() {
                        return Ok(());
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                return Err("Sign-in disabled. Sign out to stop the unresponsive shortcut helper.");
            }
            return Ok(());
        }
        if !helper().is_null() {
            return if exists && owned(helper()) {
                Ok(())
            } else {
                Err(ERROR)
            };
        }
        save(&cmd, true)?;
        if let Ok(mut child) =
            std::env::current_exe().and_then(|p| Command::new(p).arg("--pulse-shortcut").spawn())
        {
            for _ in 0..100 {
                if owned(helper()) {
                    return Ok(());
                }
                if !matches!(child.try_wait(), Ok(None)) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        if !exists && enabled() {
            let _ = change(false);
        }
        Err(ERROR)
    }
}

thread_local! {
    static HELD:Cell<bool>=const{Cell::new(false)};
}

fn chord(down: impl Fn(u16) -> bool) -> bool {
    down(VK_CONTROL) && down(VK_SHIFT) && !down(VK_MENU) && !down(VK_LWIN) && !down(VK_RWIN)
}

fn consume(
    event: &KBDLLHOOKSTRUCT,
    down: impl Fn(u16) -> bool,
    post: impl FnOnce() -> bool,
) -> bool {
    if event.vkCode != VK_ESCAPE as u32 || event.flags & LLKHF_INJECTED != 0 {
        return false;
    }
    if event.flags & LLKHF_UP != 0 {
        return HELD.replace(false);
    }
    if HELD.get() {
        return true;
    }
    if !chord(down) || !post() {
        return false;
    }
    HELD.set(true);
    true
}

// No text translation, key history or I/O. Only Escape can be consumed.
unsafe extern "system" fn shortcut(code: i32, msg: usize, data: isize) -> isize {
    unsafe {
        if code == HC_ACTION as i32 {
            let event = &*(data as *const KBDLLHOOKSTRUCT);
            if consume(
                event,
                |k| GetAsyncKeyState(k as i32) < 0,
                || PostMessageW(null_mut(), SHOW, 0, 0) != 0,
            ) {
                return 1;
            }
        }
        CallNextHookEx(null_mut(), code, msg, data)
    }
}
unsafe extern "system" fn window(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        if msg == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        DefWindowProcW(h, msg, wp, lp)
    }
}

pub fn activate_existing() -> bool {
    unsafe {
        let h = FindWindowW(w!("PulseNativeWindow"), null());
        if owned(h) && IsWindowVisible(h) != 0 {
            let popup = GetLastActivePopup(h);
            if IsIconic(h) != 0 {
                ShowWindowAsync(h, SW_RESTORE);
            }
            if SetForegroundWindow(popup) == 0 {
                FlashWindow(h, 1);
            }
            return true;
        }
        false
    }
}

fn launch() {
    if !activate_existing()
        && std::env::current_exe()
            .and_then(|p| Command::new(p).arg("--after-update").spawn())
            .is_err()
    {
        system::open(null_mut(), "Taskmgr.exe", "");
    }
}

pub fn listen() -> i32 {
    if unsafe { IsUserAnAdmin() != 0 } || !enabled() || !helper().is_null() {
        return 0;
    }
    unsafe {
        let inst = GetModuleHandleW(null());
        let cls = WNDCLASSW {
            hInstance: inst,
            lpfnWndProc: Some(window),
            lpszClassName: CLASS,
            ..zeroed()
        };
        if RegisterClassW(&cls) == 0 {
            return 1;
        }
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(shortcut), inst, 0);
        if hook.is_null() {
            return 1;
        }
        let h = CreateWindowExW(
            0,
            CLASS,
            NAME,
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if h.is_null() || !enabled() {
            UnhookWindowsHookEx(hook);
            return 1;
        }
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.hwnd.is_null() && msg.message == SHOW {
                if !enabled() {
                    break;
                }
                std::thread::spawn(launch);
            } else {
                DispatchMessageW(&msg);
            }
        }
        UnhookWindowsHookEx(hook);
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_startup_round_trip() {
        let mine = command().unwrap();
        let other = wide(r#""C:\Some Other App\Pulse.exe" --pulse-shortcut"#);
        assert_eq!(registered(&mine), Ok(false));
        save(&mine, true).unwrap();
        assert!(enabled());
        assert!(save(&other, false).is_err());
        assert!(save(&other, true).is_err());
        assert!(enabled());
        integration::set_desktop(true).unwrap();
        integration::restore().unwrap();
        assert_eq!(integration::desktop(), Ok(false));
        integration::restore().unwrap();
        assert!(!enabled());
        assert_eq!(
            unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, run_key()) },
            ERROR_SUCCESS
        );
    }
    #[test]
    fn escape_only_once() {
        let mut event = unsafe { zeroed::<KBDLLHOOKSTRUCT>() };
        let down = |k| matches!(k, VK_CONTROL | VK_SHIFT);
        assert!(!consume(&event, down, || panic!()));
        event.vkCode = VK_ESCAPE as u32;
        event.flags = LLKHF_INJECTED;
        assert!(!consume(&event, down, || panic!()));
        event.flags = 0;
        assert!(!consume(&event, down, || false));
        assert!(consume(&event, down, || true));
        assert!(consume(&event, down, || panic!()));
        event.flags = LLKHF_UP;
        assert!(consume(&event, |_| false, || panic!()));
        assert!(!consume(&event, down, || panic!()));
    }
    #[test]
    fn exact_shortcut() {
        for mask in 0u32..32 {
            let keys = [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN];
            assert_eq!(
                chord(|key| mask & (1 << keys.iter().position(|&k| k == key).unwrap()) != 0),
                mask == 3
            );
        }
    }
}

use super::*;
use std::ptr::null;
use windows_sys::Win32::System::{Registry::*, RemoteDesktop::*, Services::*, Threading::*};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
pub type Fields = Vec<String>;
unsafe fn string(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0;
        while *p.add(len) != 0 {
            len += 1
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
    }
}
pub fn services() -> Vec<Fields> {
    unsafe {
        let h = OpenSCManagerW(null(), null(), SC_MANAGER_ENUMERATE_SERVICE);
        if h.is_null() {
            return vec![];
        }
        let mut buf = vec![0u64; 32768];
        let mut out = vec![];
        let mut resume = 0;
        loop {
            let (mut needed, mut n) = (0, 0);
            let ok = EnumServicesStatusExW(
                h,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buf.as_mut_ptr().cast(),
                262144,
                &mut needed,
                &mut n,
                &mut resume,
                null(),
            );
            let more = ok == 0 && GetLastError() == ERROR_MORE_DATA && n > 0;
            for s in std::slice::from_raw_parts(
                buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                n as usize,
            ) {
                let st = s.ServiceStatusProcess;
                out.push(vec![
                    string(s.lpServiceName),
                    string(s.lpDisplayName),
                    match st.dwCurrentState {
                        SERVICE_RUNNING => "Running",
                        SERVICE_STOPPED => "Stopped",
                        SERVICE_PAUSED => "Paused",
                        _ => "Pending",
                    }
                    .into(),
                    if st.dwProcessId > 0 {
                        st.dwProcessId.to_string()
                    } else {
                        "—".into()
                    },
                ])
            }
            if !more {
                break;
            }
        }
        CloseServiceHandle(h);
        out
    }
}
pub fn users() -> Vec<Fields> {
    unsafe {
        let mut p = null_mut();
        let mut n = 0;
        let mut rows = vec![];
        if WTSEnumerateSessionsW(null_mut(), 0, 1, &mut p, &mut n) != 0 {
            for i in 0..n {
                let r = *p.add(i as usize);
                let mut buf = null_mut();
                let mut len = 0;
                if WTSQuerySessionInformationW(
                    null_mut(),
                    r.SessionId,
                    WTSUserName,
                    &mut buf,
                    &mut len,
                ) != 0
                {
                    let user = string(buf);
                    WTSFreeMemory(buf.cast());
                    if !user.is_empty() {
                        rows.push(vec![
                            user,
                            r.SessionId.to_string(),
                            if r.State == WTSActive {
                                "Active"
                            } else {
                                "Disconnected"
                            }
                            .into(),
                        ])
                    }
                }
            }
            WTSFreeMemory(p.cast());
        }
        rows
    }
}
fn approval(root: HKEY, key: &str, name: &str) -> String {
    unsafe {
        let mut data = [0u8; 64];
        let mut size = 64;
        let sub =
            format!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\{key}");
        let code = RegGetValueW(
            root,
            wide(&sub).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        );
        match (code, data[0]) {
            (0, 3 | 7) => "Disabled",
            (0, 2 | 6) => "Enabled",
            (2, _) => "Listed",
            _ => "Unknown",
        }
        .into()
    }
}
pub fn startups() -> Vec<Fields> {
    let mut out = Vec::new();
    for (root, scope, base) in [
        (HKEY_CURRENT_USER, "Current user", "APPDATA"),
        (HKEY_LOCAL_MACHINE, "All users", "PROGRAMDATA"),
    ] {
        for (flag, sub) in [(KEY_WOW64_64KEY, "Run"), (KEY_WOW64_32KEY, "Run32")] {
            if root == HKEY_CURRENT_USER && sub == "Run32" {
                continue;
            }
            unsafe {
                let mut h = null_mut();
                if RegOpenKeyExW(
                    root,
                    w!(r"Software\Microsoft\Windows\CurrentVersion\Run"),
                    0,
                    KEY_READ | flag,
                    &mut h,
                ) != 0
                {
                    continue;
                }
                let mut key = vec![0u16; 16384];
                let mut data = vec![0u16; 32768];
                for i in 0..4096 {
                    let (mut k, mut d, mut t) = (key.len() as u32, (data.len() * 2) as u32, 0);
                    let rc = RegEnumValueW(
                        h,
                        i,
                        key.as_mut_ptr(),
                        &mut k,
                        null(),
                        &mut t,
                        data.as_mut_ptr().cast(),
                        &mut d,
                    );
                    if rc == ERROR_NO_MORE_ITEMS {
                        break;
                    }
                    if rc != 0 || !matches!(t, REG_SZ | REG_EXPAND_SZ) {
                        continue;
                    }
                    let name = String::from_utf16_lossy(&key[..k as usize]);
                    let cmd = String::from_utf16_lossy(&data[..d as usize / 2])
                        .trim_end_matches('\0')
                        .to_string();
                    out.push(vec![
                        name.clone(),
                        scope.into(),
                        approval(root, sub, &name),
                        cmd,
                        sub.to_string(),
                    ]);
                }
                RegCloseKey(h);
            }
        }
        if let Ok(folder) = std::env::var(base) {
            let path = std::path::Path::new(&folder)
                .join(r"Microsoft\Windows\Start Menu\Programs\Startup");
            if let Ok(dir) = std::fs::read_dir(path) {
                for entry in dir.flatten() {
                    let n = entry.file_name().to_string_lossy().into_owned();
                    if !n.eq_ignore_ascii_case("desktop.ini") {
                        out.push(vec![
                            n.clone(),
                            scope.into(),
                            approval(root, "StartupFolder", &n),
                            entry.path().display().to_string(),
                            "StartupFolder".into(),
                        ])
                    }
                }
            }
        }
    }
    out
}
pub fn can_close(row: &Row) -> bool {
    !row.path.is_empty()
        && row.id != std::process::id()
        && row.id > 4
        && row.session != 0
        && !row.path.to_lowercase().starts_with(
            &(std::env::var("WINDIR")
                .unwrap_or_else(|_| r"C:\Windows".into())
                .to_lowercase()
                + "\\"),
        )
}
pub fn confirm(h: HWND, text: &str) -> bool {
    unsafe {
        MessageBoxW(
            h,
            wide(text).as_ptr(),
            w!("Pulse"),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) == IDYES
    }
}
pub fn warning(h: HWND, s: &str) {
    unsafe {
        MessageBoxW(h, wide(s).as_ptr(), w!("Pulse"), MB_OK | MB_ICONINFORMATION);
    }
}
fn trusted_tool(file: &str) -> Option<String> {
    use windows_sys::Win32::System::SystemInformation::{
        GetSystemDirectoryW, GetWindowsDirectoryW,
    };
    let mut path = [0u16; 512];
    let count = match file {
        "ms-settings:datausage" | "ms-settings:startupapps" => return Some(file.to_owned()),
        "Taskmgr.exe" | "services.msc" => unsafe {
            GetSystemDirectoryW(path.as_mut_ptr(), path.len() as u32)
        },
        "explorer.exe" => unsafe { GetWindowsDirectoryW(path.as_mut_ptr(), path.len() as u32) },
        _ => return None,
    } as usize;
    if count == 0 || count >= path.len() {
        return None;
    }
    Some(format!(
        r"{}\{}",
        String::from_utf16(&path[..count]).ok()?,
        file
    ))
}
#[test]
fn tool_paths() {
    for tool in ["Taskmgr.exe", "services.msc", "explorer.exe"] {
        assert!(std::path::Path::new(&trusted_tool(tool).unwrap()).is_absolute());
    }
    assert!(trusted_tool("other.exe").is_none());
    assert!(trusted_tool("ms-settings:unknown").is_none());
}
pub fn open(h: HWND, file: &str, params: &str) {
    let Some(file) = trusted_tool(file) else {
        warning(h, "Windows tool unavailable.");
        return;
    };
    unsafe {
        if ShellExecuteW(
            h,
            null(),
            wide(&file).as_ptr(),
            wide(params).as_ptr(),
            null(),
            SW_SHOWNORMAL,
        ) as isize
            <= 32
        {
            warning(h, "Windows could not open this item.")
        }
    }
}
unsafe extern "system" fn find_window(hwnd: HWND, arg: LPARAM) -> i32 {
    unsafe {
        let pair = &mut *(arg as *mut (u32, HWND));
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == pair.0 && IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
            pair.1 = hwnd;
            return 0;
        }
        1
    }
}
pub fn close(h: HWND, r: &Row, force: bool) {
    if !can_close(r)
        || !confirm(
            h,
            &if force {
                format!(
                    "End {} (PID {}) immediately? Unsaved work will be lost.",
                    r.name, r.id
                )
            } else {
                format!(
                    "Ask {} (PID {}) to close? Save your work first.",
                    r.name, r.id
                )
            },
        )
    {
        return;
    }
    if !close_verified(r, force) {
        warning(
            h,
            "The process changed, has no main window, or Windows declined the request.",
        )
    }
}
pub(crate) fn close_verified(r: &Row, force: bool) -> bool {
    if !can_close(r) {
        return false;
    }
    unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | if force { PROCESS_TERMINATE } else { 0 },
            0,
            r.id,
        );
        if handle.is_null() {
            false
        } else {
            let mut ts: [FILETIME; 4] = zeroed();
            let same = GetProcessTimes(handle, &mut ts[0], &mut ts[1], &mut ts[2], &mut ts[3]) != 0
                && ((ts[0].dwHighDateTime as u64) << 32 | ts[0].dwLowDateTime as u64)
                    + 504911232000000000
                    == r.born;
            let ok = if !same {
                false
            } else if force {
                TerminateProcess(handle, 1) != 0
            } else {
                let mut target: (u32, HWND) = (r.id, null_mut());
                EnumWindows(Some(find_window), &mut target as *mut _ as isize);
                let mut pid = 0;
                !target.1.is_null()
                    && GetWindowThreadProcessId(target.1, &mut pid) != 0
                    && pid == r.id
                    && PostMessageW(target.1, WM_CLOSE, 0, 0) != 0
            };
            CloseHandle(handle);
            ok
        }
    }
}

const PRIORITIES: [(u32, &str); 5] = [
    (IDLE_PRIORITY_CLASS, "Low"),
    (BELOW_NORMAL_PRIORITY_CLASS, "Below normal"),
    (NORMAL_PRIORITY_CLASS, "Normal"),
    (ABOVE_NORMAL_PRIORITY_CLASS, "Above normal"),
    (HIGH_PRIORITY_CLASS, "High"),
];
pub fn add_actions(menu: HMENU, r: &Row) {
    unsafe {
        AppendMenuW(
            menu,
            if r.path.is_empty() {
                MF_GRAYED
            } else {
                MF_STRING
            },
            5,
            w!("File properties"),
        );
        AppendMenuW(menu, MF_STRING, 6, w!("Go to details"));
        AppendMenuW(menu, MF_STRING, 7, w!("Go to services"));
        if main_window(r.id).is_some() {
            AppendMenuW(menu, MF_STRING, 8, w!("Switch to"));
        }
        if !can_close(r) {
            return;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, r.id);
        if h.is_null() {
            return;
        }
        let priorities = CreatePopupMenu();
        let now = GetPriorityClass(h);
        for (i, (class, label)) in PRIORITIES.iter().enumerate() {
            AppendMenuW(
                priorities,
                if *class == now { MF_CHECKED } else { MF_STRING },
                10 + i,
                wide(label).as_ptr(),
            );
        }
        AppendMenuW(menu, MF_POPUP, priorities as usize, w!("Set priority"));
        let (mut mask, mut available) = (0, 0);
        if GetProcessAffinityMask(h, &mut mask, &mut available) != 0 && available > 0 {
            let affinity = CreatePopupMenu();
            AppendMenuW(affinity, MF_STRING, 99, w!("All processors"));
            for n in 0..usize::BITS {
                if available & (1usize << n) != 0 {
                    AppendMenuW(
                        affinity,
                        if mask & (1usize << n) != 0 {
                            MF_CHECKED
                        } else {
                            MF_STRING
                        },
                        100 + n as usize,
                        wide(&format!("CPU {n}")).as_ptr(),
                    );
                }
            }
            AppendMenuW(menu, MF_POPUP, affinity as usize, w!("Processor affinity"));
        }
        CloseHandle(h);
        AppendMenuW(menu, MF_STRING, 21, w!("Enable power throttling…"));
        AppendMenuW(menu, MF_STRING, 22, w!("Restore automatic power policy…"));
    }
}
pub fn adjust(hwnd: HWND, r: &Row, choice: i32) {
    if choice == 5 {
        unsafe {
            windows_sys::Win32::UI::Shell::SHObjectProperties(
                hwnd,
                2,
                wide(&r.path).as_ptr(),
                null(),
            );
        }
        return;
    }
    if !can_close(r) {
        return;
    }
    let action = match choice {
        10..=14 => format!(
            "Change priority to {}",
            PRIORITIES[(choice - 10) as usize].1
        ),
        21 => "Enable execution speed throttling".into(),
        22 => "Restore the Windows power policy".into(),
        99 => "Allow all processors".into(),
        100..=163 => format!("Toggle CPU {} in the affinity mask", choice - 100),
        _ => return,
    };
    if !confirm(
        hwnd,
        &format!(
            "{action} for {} (PID {})? This can affect performance.",
            r.name, r.id
        ),
    ) {
        return;
    }
    let ok = unsafe {
        let h = OpenProcess(
            PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            r.id,
        );
        if h.is_null() {
            false
        } else {
            let mut ts: [FILETIME; 4] = zeroed();
            let same = GetProcessTimes(h, &mut ts[0], &mut ts[1], &mut ts[2], &mut ts[3]) != 0
                && ((ts[0].dwHighDateTime as u64) << 32 | ts[0].dwLowDateTime as u64)
                    + 504911232000000000
                    == r.born;
            let success = same
                && match choice {
                    10..=14 => SetPriorityClass(h, PRIORITIES[(choice - 10) as usize].0) != 0,
                    21 | 22 => {
                        let flag = if choice == 21 {
                            PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                        } else {
                            0
                        };
                        let cfg = PROCESS_POWER_THROTTLING_STATE {
                            Version: 1,
                            ControlMask: flag,
                            StateMask: flag,
                        };
                        SetProcessInformation(
                            h,
                            ProcessPowerThrottling,
                            (&cfg as *const PROCESS_POWER_THROTTLING_STATE).cast(),
                            size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                        ) != 0
                    }
                    _ => {
                        let (mut mask, mut sys) = (0, 0);
                        if GetProcessAffinityMask(h, &mut mask, &mut sys) == 0 {
                            false
                        } else {
                            let new = if choice == 99 {
                                sys
                            } else {
                                mask ^ (1usize << (choice - 100))
                            };
                            new != 0 && SetProcessAffinityMask(h, new) != 0
                        }
                    }
                };
            CloseHandle(h);
            success
        }
    };
    if !ok {
        warning(
            hwnd,
            "The process changed or Windows declined this operation. At least one processor must remain enabled.",
        )
    }
}
pub fn user_menu(h: HWND, id: u32) {
    let Some(row) = users().into_iter().find(|r| r[1] == id.to_string()) else {
        return;
    };
    let name = &row[0];
    unsafe {
        let mut pt = zeroed();
        GetCursorPos(&mut pt);
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, 1, w!("View processes"));
        AppendMenuW(menu, MF_STRING, 2, w!("Disconnect…"));
        AppendMenuW(menu, MF_STRING, 3, w!("Sign out…"));
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            h,
            null(),
        );
        DestroyMenu(menu);
        if choice == 1 {
            run_action(h, Action::Session(id));
            return;
        }
        if choice == 0 {
            return;
        }
        let question = if choice == 2 {
            format!("Disconnect {name} from session {id}? Their applications will stay open.")
        } else {
            format!("Sign out {name} from session {id}? Unsaved work will be lost.")
        };
        if !confirm(h, &question) {
            return;
        }
        if !users()
            .iter()
            .any(|r| r[0] == *name && r[1] == id.to_string())
        {
            warning(h, "This session has changed.");
            return;
        }
        let ok = if choice == 2 {
            WTSDisconnectSession(null_mut(), id, 0)
        } else {
            WTSLogoffSession(null_mut(), id, 0)
        };
        if ok == 0 {
            warning(h, "Windows declined the session change.")
        }
    }
}

pub fn hardware(k: usize) -> String {
    unsafe {
        match k {
            0 => {
                let mut buf = [0u16; 256];
                let mut bytes = 512;
                RegGetValueW(
                    HKEY_LOCAL_MACHINE,
                    w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
                    w!("ProcessorNameString"),
                    RRF_RT_REG_SZ,
                    null_mut(),
                    buf.as_mut_ptr().cast(),
                    &mut bytes,
                );
                let name = String::from_utf16_lossy(&buf)
                    .trim_end_matches('\0')
                    .trim()
                    .to_owned();
                let secs = windows_sys::Win32::System::SystemInformation::GetTickCount64() / 1000;
                format!(
                    "{name}    ·    Uptime {}d {:02}:{:02}:{:02}",
                    secs / 86400,
                    secs / 3600 % 24,
                    secs / 60 % 60,
                    secs % 60
                )
            }
            1 => {
                use windows_sys::Win32::System::ProcessStatus::*;
                let mut p = zeroed();
                if K32GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32) == 0 {
                    return String::new();
                }
                let pages = |x: usize| num((x * p.PageSize) as f64 / 1073741824., " GB", 1);
                format!(
                    "Committed {} of {}    ·    Cached {}    ·    Kernel {}",
                    pages(p.CommitTotal),
                    pages(p.CommitLimit),
                    pages(p.SystemCache),
                    pages(p.KernelTotal)
                )
            }
            2 => {
                let mut d: DISPLAY_DEVICEW = zeroed();
                d.cb = size_of::<DISPLAY_DEVICEW>() as u32;
                if EnumDisplayDevicesW(null(), 0, &mut d, 0) != 0 {
                    String::from_utf16_lossy(&d.DeviceString)
                        .trim_end_matches('\0')
                        .to_string()
                } else {
                    String::new()
                }
            }
            _ => String::new(),
        }
    }
}
fn main_window(id: u32) -> Option<HWND> {
    unsafe {
        let mut target: (u32, HWND) = (id, null_mut());
        EnumWindows(Some(find_window), &mut target as *mut _ as isize);
        (!target.1.is_null()).then_some(target.1)
    }
}
pub fn switch_to(h: HWND, r: &Row) {
    if let Some(target) = main_window(r.id) {
        unsafe {
            let mut pid = 0;
            if GetWindowThreadProcessId(target, &mut pid) != 0 && pid == r.id {
                if IsIconic(target) != 0 {
                    ShowWindowAsync(target, SW_RESTORE);
                }
                if SetForegroundWindow(target) != 0 {
                    return;
                }
            }
        }
    }
    warning(
        h,
        "The app has no available window or Windows prevented the switch.",
    )
}
pub fn service_menu(h: HWND, name: &str, stopped: bool, pid: Option<u32>) -> Option<u32> {
    let choice = unsafe {
        let p = CreatePopupMenu();
        let mut pt = zeroed();
        GetCursorPos(&mut pt);
        AppendMenuW(
            p,
            MF_STRING,
            1,
            if stopped {
                w!("Start…")
            } else {
                w!("Stop…")
            },
        );
        if !stopped {
            AppendMenuW(p, MF_STRING, 2, w!("Restart…"));
        }
        if pid.is_some() {
            AppendMenuW(p, MF_STRING, 3, w!("Go to details"));
        }
        AppendMenuW(p, MF_STRING, 4, w!("Open Services"));
        let result = TrackPopupMenu(p, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
        DestroyMenu(p);
        result
    };
    match choice {
        3 => return pid,
        4 => {
            open(h, "services.msc", "");
            return None;
        }
        1 | 2 => {}
        _ => return None,
    }
    let restart = choice == 2;
    let verb = if restart {
        "Restart"
    } else if stopped {
        "Start"
    } else {
        "Stop"
    };
    if confirm(
        h,
        &format!("{verb} {name}? This may interrupt other programs."),
    ) {
        let name = name.to_owned();
        std::thread::spawn(move || {
            if let Err(e) = change_service(&name, stopped, restart, pid) {
                warning(null_mut(), &format!("{name} · {e}"))
            }
        });
    }
    None
}
struct ServiceHandle(SC_HANDLE);
impl Drop for ServiceHandle {
    fn drop(&mut self) {
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}
fn change_service(
    name: &str,
    stopped: bool,
    restart: bool,
    pid: Option<u32>,
) -> Result<(), String> {
    unsafe {
        let err = || std::io::Error::last_os_error().to_string();
        let mgr = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
        if mgr.is_null() {
            return Err(err());
        }
        let mgr = ServiceHandle(mgr);
        let access = SERVICE_QUERY_STATUS
            | if stopped || restart { SERVICE_START } else { 0 }
            | if !stopped { SERVICE_STOP } else { 0 };
        let s = OpenServiceW(mgr.0, wide(name).as_ptr(), access);
        if s.is_null() {
            return Err(err());
        }
        let s = ServiceHandle(s);
        let query = || {
            let mut status: SERVICE_STATUS_PROCESS = zeroed();
            let mut needed = 0;
            if QueryServiceStatusEx(
                s.0,
                SC_STATUS_PROCESS_INFO,
                std::ptr::from_mut(&mut status).cast(),
                size_of_val(&status) as u32,
                &mut needed,
            ) == 0
            {
                return Err(err());
            }
            Ok(status)
        };
        let status = query()?;
        if status.dwCurrentState
            != if stopped {
                SERVICE_STOPPED
            } else {
                SERVICE_RUNNING
            }
            || pid.unwrap_or_default() != status.dwProcessId
        {
            return Err("Service changed. Refresh and try again.".into());
        }
        let wait = |goal| {
            wait_for(
                goal,
                || query().map(|s| s.dwCurrentState),
                || std::thread::sleep(std::time::Duration::from_millis(250)),
            )
        };
        if !stopped {
            if ControlService(s.0, SERVICE_CONTROL_STOP, &mut zeroed()) == 0 {
                return Err(err());
            }
            wait(SERVICE_STOPPED)?;
        }
        if stopped || restart {
            if StartServiceW(s.0, 0, null()) == 0 {
                return Err(format!("Could not start the service. {}", err()));
            }
            wait(SERVICE_RUNNING)?;
        }
        Ok(())
    }
}
fn wait_for(
    goal: u32,
    mut query: impl FnMut() -> Result<u32, String>,
    mut delay: impl FnMut(),
) -> Result<(), String> {
    for _ in 0..120 {
        let status = query()?;
        if status == goal {
            return Ok(());
        }
        if status == SERVICE_STOPPED && goal == SERVICE_RUNNING {
            return Err("The service stopped during startup.".into());
        }
        delay()
    }
    Err("Timed out after 30 seconds. Check the current service state.".into())
}
#[test]
fn service_transitions() {
    let mut states = [SERVICE_STOP_PENDING, SERVICE_STOPPED].into_iter();
    assert!(wait_for(SERVICE_STOPPED, || Ok(states.next().unwrap()), || {}).is_ok());
    assert!(wait_for(SERVICE_RUNNING, || Ok(SERVICE_START_PENDING), || {}).is_err());
    assert!(wait_for(SERVICE_RUNNING, || Ok(SERVICE_STOPPED), || {}).is_err());
    assert!(wait_for(SERVICE_RUNNING, || Err("denied".into()), || {}).is_err());
}

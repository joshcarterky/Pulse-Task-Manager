use super::*;
use std::{os::windows::io::AsRawHandle, ptr::null, sync::Mutex};
use windows_sys::Win32::System::{
    Diagnostics::{Debug::*, ToolHelp::*},
    Threading::*,
};
struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn verified(r: &Row, access: u32) -> Result<Owned, String> {
    unsafe {
        let handle = OpenProcess(access | PROCESS_QUERY_LIMITED_INFORMATION, 0, r.id);
        if handle.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let h = Owned(handle);
        let mut ts: [FILETIME; 4] = zeroed();
        if GetProcessTimes(h.0, &mut ts[0], &mut ts[1], &mut ts[2], &mut ts[3]) == 0
            || ((ts[0].dwHighDateTime as u64) << 32 | ts[0].dwLowDateTime as u64)
                + 504911232000000000
                != r.born
        {
            return Err("Process identity changed.".into());
        }
        Ok(h)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Policy {
    priority: u32,
    mask: u32,
    state: u32,
}
const ECO: Policy = Policy {
    priority: IDLE_PRIORITY_CLASS,
    mask: 1,
    state: 1,
};
thread_local! {static SAVED:RefCell<HashMap<Key,Policy>>=RefCell::new(HashMap::new());}
fn policy(h: HANDLE) -> Result<Policy, String> {
    unsafe {
        let mut p = PROCESS_POWER_THROTTLING_STATE {
            Version: 1,
            ControlMask: 0,
            StateMask: 0,
        };
        let priority = GetPriorityClass(h);
        if priority == 0
            || GetProcessInformation(
                h,
                ProcessPowerThrottling,
                (&mut p as *mut PROCESS_POWER_THROTTLING_STATE).cast(),
                size_of_val(&p) as u32,
            ) == 0
        {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(Policy {
            priority,
            mask: p.ControlMask,
            state: p.StateMask,
        })
    }
}
fn set(h: HANDLE, old: Policy, to: Policy) -> Result<(), String> {
    unsafe {
        if SetPriorityClass(h, to.priority) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let p = PROCESS_POWER_THROTTLING_STATE {
            Version: 1,
            ControlMask: to.mask,
            StateMask: to.state,
        };
        if SetProcessInformation(
            h,
            ProcessPowerThrottling,
            (&p as *const PROCESS_POWER_THROTTLING_STATE).cast(),
            size_of_val(&p) as u32,
        ) == 0
        {
            let reason = std::io::Error::last_os_error().to_string();
            if SetPriorityClass(h, old.priority) == 0 {
                return Err(format!("{reason} Could not restore previous priority."));
            }
            return Err(reason);
        }
        Ok(())
    }
}
fn efficient(p: Policy) -> bool {
    p.priority == IDLE_PRIORITY_CLASS && p.mask & p.state & 1 != 0
}
fn switch(r: &Row, on: bool) -> Result<(), String> {
    let h = verified(r, PROCESS_SET_INFORMATION)?;
    let old = policy(h.0)?;
    if efficient(old) == on {
        return Err("The process policy changed. Reopen its menu.".into());
    }
    let target = if on {
        Policy {
            priority: ECO.priority,
            mask: old.mask | 1,
            state: old.state | 1,
        }
    } else {
        SAVED
            .with_borrow(|map| map.get(&key(r)).copied())
            .unwrap_or(Policy {
                priority: NORMAL_PRIORITY_CLASS,
                mask: old.mask & !1,
                state: old.state & !1,
            })
    };
    set(h.0, old, target)?;
    SAVED.with_borrow_mut(|map| {
        if on {
            map.insert(key(r), old)
        } else {
            map.remove(&key(r))
        }
    });
    Ok(())
}
pub fn add(p: HMENU, r: &Row) {
    unsafe {
        AppendMenuW(p, MF_STRING, 31, w!("Analyze wait chain"));
        if !system::can_close(r) {
            return;
        }
        let current = verified(r, 0)
            .and_then(|h| policy(h.0))
            .is_ok_and(efficient);
        AppendMenuW(
            p,
            MF_STRING,
            if current { 33 } else { 32 },
            if current {
                w!("Turn off Efficiency mode…")
            } else {
                w!("Efficiency mode…")
            },
        );
        AppendMenuW(p, MF_STRING, 34, w!("Create diagnostic minidump…"));
        AppendMenuW(p, MF_STRING, 35, w!("Create full app dump…"));
    }
}
#[allow(non_upper_case_globals)]
fn analyze(r: &Row) -> Result<String, String> {
    unsafe {
        let _proc = verified(r, 0)?;
        let handle = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if handle == INVALID_HANDLE_VALUE {
            return Err("Thread list unavailable.".into());
        }
        let snapshot = Owned(handle);
        let session = OpenThreadWaitChainSession(0, None);
        if session.is_null() {
            return Err("Windows wait-chain analysis unavailable.".into());
        }
        let mut info: THREADENTRY32 = zeroed();
        info.dwSize = size_of_val(&info) as u32;
        let mut ok = Thread32First(snapshot.0, &mut info);
        let (mut valid, mut skipped, mut blocked, mut cycles) = (0, 0, 0, 0);
        let mut detail = String::new();
        while ok != 0 {
            if info.th32OwnerProcessID == r.id {
                let mut nodes: [WAITCHAIN_NODE_INFO; 16] = zeroed();
                let mut count = 16;
                let mut cycle = 0;
                if GetThreadWaitChain(
                    session,
                    0,
                    WCT_OUT_OF_PROC_FLAG,
                    info.th32ThreadID,
                    &mut count,
                    nodes.as_mut_ptr(),
                    &mut cycle,
                ) != 0
                    && count > 0
                    && count <= 16
                {
                    valid += 1;
                    if cycle != 0 {
                        cycles += 1
                    }
                    if count > 1 || nodes[0].ObjectStatus == WctStatusBlocked {
                        blocked += 1;
                        if blocked <= 12 {
                            let mut chain = vec![];
                            for n in &nodes[..count as usize] {
                                if n.ObjectType == WctThreadType {
                                    let obj = n.Anonymous.ThreadObject;
                                    chain.push(format!(
                                        "PID {} / TID {}",
                                        obj.ProcessId, obj.ThreadId
                                    ))
                                } else {
                                    chain.push(
                                        match n.ObjectType {
                                            WctCriticalSectionType => "critical section",
                                            WctMutexType => "mutex",
                                            WctSendMessageType => "window message",
                                            WctThreadWaitType => "thread wait",
                                            _ => "wait object",
                                        }
                                        .into(),
                                    )
                                }
                            }
                            detail.push_str(&format!(
                                "\n{}{}",
                                if cycle != 0 { "Cycle · " } else { "" },
                                chain.join(" → ")
                            ));
                        }
                    }
                } else {
                    skipped += 1
                }
            }
            ok = Thread32Next(snapshot.0, &mut info)
        }
        CloseThreadWaitChainSession(session);
        Ok(format!(
            "{} · PID {}\n{valid} threads analyzed · {blocked} waiting · {cycles} cycles · {skipped} unavailable\nShowing up to 12 waits. A wait alone does not mean a deadlock.\n{detail}",
            r.name, r.id
        ))
    }
}
static DUMP_LOCK: Mutex<()> = Mutex::new(());
fn diagnostic(r: &Row, full: bool) -> Result<String, String> {
    let _guard = DUMP_LOCK
        .lock()
        .map_err(|_| "Diagnostic writer unavailable")?;
    if !system::can_close(r) {
        return Err("Choose a regular desktop application.".into());
    }
    let p = verified(r, PROCESS_QUERY_INFORMATION | PROCESS_VM_READ)?;
    #[cfg(test)]
    let dir = std::path::PathBuf::from("work/diagnostic-fixture");
    #[cfg(not(test))]
    let dir = std::path::PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or("Local storage unavailable")?,
    )
    .join("Desktop Foundry/Pulse Native/Diagnostics");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("Pulse-{}-{}.dmp", r.id, unsafe {
        windows_sys::Win32::System::SystemInformation::GetTickCount64()
    }));
    let file = std::fs::File::create_new(&path).map_err(|e| e.to_string())?;
    if unsafe {
        MiniDumpWriteDump(
            p.0,
            r.id,
            file.as_raw_handle(),
            if full {
                MiniDumpWithFullMemory
            } else {
                MiniDumpNormal
            },
            null(),
            null(),
            null(),
        )
    } == 0
    {
        return Err(format!(
            "{} · An incomplete file may remain at {}",
            std::io::Error::last_os_error(),
            path.display()
        ));
    }
    Ok(format!(
        "{} saved locally.\n{}",
        if full {
            "Full app dump"
        } else {
            "Diagnostic minidump"
        },
        path.display()
    ))
}
pub fn run(h: HWND, r: Row, choice: i32) {
    if choice == 32 || choice == 33 {
        let on = choice == 32;
        if !system::can_close(&r)
            || !system::confirm(
                h,
                &format!(
                    "{} for {} (PID {})?",
                    if on {
                        "Enable Efficiency mode (low priority and EcoQoS)"
                    } else {
                        "Restore priority and power policy (Windows defaults if no saved policy)"
                    },
                    r.name,
                    r.id
                ),
            )
        {
            return;
        }
        if let Err(e) = switch(&r, on) {
            system::warning(h, &e)
        }
        return;
    }
    if choice == 35
        && !system::confirm(
            h,
            &format!(
                "Save the entire readable memory of {} (PID {}) to a local file? It may contain private data and take several GB. Keep the file private. No automatic upload.",
                r.name, r.id
            ),
        )
    {
        return;
    }
    if choice == 34
        && !system::confirm(
            h,
            &format!(
                "Create a local diagnostic minidump for {} (PID {})? It may include private data from thread stacks. No automatic upload.",
                r.name, r.id
            ),
        )
    {
        return;
    }
    std::thread::spawn(move || {
        let answer = if choice == 31 {
            analyze(&r)
        } else {
            diagnostic(&r, choice == 35)
        };
        system::warning(
            null_mut(),
            &answer.unwrap_or_else(|e| format!("Diagnostic failed · {e}")),
        )
    });
}
#[test]
fn policy_detection() {
    assert!(efficient(ECO));
    assert!(!efficient(Policy {
        priority: NORMAL_PRIORITY_CLASS,
        ..ECO
    }));
    assert!(!efficient(Policy { state: 0, ..ECO }));
}
#[test]
fn reject_reused_pid() {
    assert!(
        verified(
            &Row {
                id: std::process::id(),
                born: 1,
                ..Default::default()
            },
            0
        )
        .is_err()
    )
}

#[cfg(test)]
mod validation {
    use super::*;
    #[test]
    fn wait_fixture() {
        if std::env::var_os("PULSE_TEST_CHILD").is_some() {
            let _ = std::io::stdin().read_line(&mut String::new());
        }
    }
    #[test]
    fn disposable_process() {
        use std::process::{Command, Stdio};
        let mut child = Command::new(std::env::current_exe().unwrap())
            .env_clear()
            .env("SystemRoot", std::env::var("SystemRoot").unwrap())
            .env("PULSE_TEST_CHILD", "1")
            .args(["--exact", "diagnostics::validation::wait_fixture"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(250));
        let r = Engine::default()
            .sample(cores())
            .unwrap()
            .rows
            .into_iter()
            .find(|r| r.id == child.id())
            .unwrap();
        let h = verified(&r, 0).unwrap();
        let initial = policy(h.0).unwrap();
        assert!(!efficient(initial));
        switch(&r, true).unwrap();
        assert!(efficient(policy(h.0).unwrap()));
        switch(&r, false).unwrap();
        assert_eq!(initial, policy(h.0).unwrap());
        let report = analyze(&r).unwrap();
        assert!(report.contains("threads analyzed") && !report.contains("\n0 threads"));
        for full in [false, true] {
            let report = diagnostic(&r, full).unwrap();
            let path = std::path::Path::new(report.lines().last().unwrap());
            assert!(path.starts_with("work"));
            let header = std::fs::read(path).unwrap();
            assert!(header.starts_with(b"MDMP"));
            assert_eq!(header[24] & 2 != 0, full);
            std::fs::remove_file(path).unwrap();
        }
        let mut stale = r.clone();
        stale.born += 1;
        assert!(!system::close_verified(&stale, true));
        assert!(system::close_verified(&r, true));
        assert_eq!(child.wait().unwrap().code(), Some(1));
    }
}

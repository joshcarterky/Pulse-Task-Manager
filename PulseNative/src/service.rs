//! On-demand LocalService. Only the administrator-configured account can read totals.
mod trace;
use std::{
    collections::HashMap,
    io::Write,
    mem::zeroed,
    os::windows::io::FromRawHandle,
    ptr::{null, null_mut},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, SECURITY_ATTRIBUTES},
    Storage::FileSystem::*,
    System::{Pipes::*, Services::*},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
static STOP: AtomicBool = AtomicBool::new(false);
unsafe extern "system" fn control(
    code: u32,
    _: u32,
    _: *mut std::ffi::c_void,
    _: *mut std::ffi::c_void,
) -> u32 {
    match code {
        SERVICE_CONTROL_STOP => STOP.store(true, Ordering::Relaxed),
        SERVICE_CONTROL_INTERROGATE => (),
        _ => return ERROR_CALL_NOT_IMPLEMENTED,
    }
    0
}
fn serve() -> Result<(), u32> {
    // Never accept a reader identity or commands from StartService arguments.
    let sid = std::env::args().nth(1).ok_or(ERROR_INVALID_PARAMETER)?;
    if !sid.starts_with("S-1-5-21-") || !sid[9..].bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err(ERROR_INVALID_PARAMETER);
    }
    let acl = wide(&format!("D:P(A;;GA;;;SY)(A;;RC;;;OW)(A;;GR;;;{sid})"));
    let mut pipe = unsafe {
        let mut sa = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: null_mut(),
            bInheritHandle: 0,
        };
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            acl.as_ptr(),
            1,
            &mut sa.lpSecurityDescriptor,
            null_mut(),
        ) == 0
        {
            return Err(GetLastError());
        }
        let h = CreateNamedPipeW(
            wide(trace::CHANNEL).as_ptr(),
            PIPE_ACCESS_OUTBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_MESSAGE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            65536,
            0,
            0,
            &sa,
        );
        let err = GetLastError();
        LocalFree(sa.lpSecurityDescriptor);
        if h == INVALID_HANDLE_VALUE {
            return Err(err);
        }
        let deadline = Instant::now() + Duration::from_secs(8);
        let f = std::fs::File::from_raw_handle(h);
        while ConnectNamedPipe(h, null_mut()) == 0 {
            match GetLastError() {
                ERROR_PIPE_CONNECTED => break,
                ERROR_PIPE_LISTENING
                    if Instant::now() < deadline && !STOP.load(Ordering::Relaxed) =>
                {
                    std::thread::sleep(Duration::from_millis(50))
                }
                e => return Err(e),
            }
        }
        f
    };
    let trace = trace::Trace::start()?;
    let mut buf = Vec::with_capacity(4096);
    while !STOP.load(Ordering::Relaxed) {
        trace::packet(trace.drain(), &mut buf);
        for frame in buf.chunks(32000) {
            let start = Instant::now();
            loop {
                match pipe.write(frame) {
                    Ok(0)
                        if start.elapsed() < Duration::from_secs(10)
                            && !STOP.load(Ordering::Relaxed) =>
                    {
                        std::thread::sleep(Duration::from_millis(250))
                    }
                    Ok(n) if n == frame.len() => break,
                    _ => return Ok(()),
                }
            }
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}
unsafe extern "system" fn run(_: u32, _: *mut *mut u16) {
    unsafe {
        let h = RegisterServiceCtrlHandlerExW(wide("PulseNetwork").as_ptr(), Some(control), null());
        if h.is_null() {
            return;
        }
        let mut state = SERVICE_STATUS {
            dwServiceType: SERVICE_WIN32_OWN_PROCESS,
            dwCurrentState: SERVICE_RUNNING,
            dwControlsAccepted: SERVICE_ACCEPT_STOP,
            ..zeroed()
        };
        if SetServiceStatus(h, &state) == 0 {
            return;
        }
        state.dwWin32ExitCode = serve().err().unwrap_or(0);
        state.dwCurrentState = SERVICE_STOPPED;
        state.dwControlsAccepted = 0;
        SetServiceStatus(h, &state);
    }
}
fn main() {
    let mut name = wide("PulseNetwork");
    unsafe {
        let entries = [
            SERVICE_TABLE_ENTRYW {
                lpServiceName: name.as_mut_ptr(),
                lpServiceProc: Some(run),
            },
            zeroed(),
        ];
        StartServiceCtrlDispatcherW(entries.as_ptr());
    }
}

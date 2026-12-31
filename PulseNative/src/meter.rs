//! The privileged process only produces (PID, bytes received, bytes sent).
//! A local, single-client, one-way pipe ties its lifetime to the UI.
use super::*;
use crate::network::{Bytes, Trace};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    os::windows::{
        ffi::OsStrExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    time::Duration,
};
use windows_sys::Win32::{
    Storage::FileSystem::*,
    System::{Pipes::*, Threading::*},
    UI::Shell::*,
};

fn pipe_name(pid: u32) -> String {
    format!(r"\\.\pipe\Pulse-net-v1-{pid}")
}
fn problem() -> u32 {
    std::io::Error::last_os_error().raw_os_error().unwrap_or(1) as u32
}
pub(crate) fn same_executable(pid: u32) -> bool {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut buf = vec![0u16; 32768];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        ok != 0
            && std::env::current_exe().is_ok_and(|p| {
                p.as_os_str()
                    .encode_wide()
                    .eq(buf[..len as usize].iter().copied())
            })
    }
}
pub fn helper(parent: u32) -> Result<(), u32> {
    let mut out = OpenOptions::new()
        .write(true)
        .security_qos_flags(SECURITY_ANONYMOUS)
        .open(pipe_name(parent))
        .map_err(|_| problem())?;
    let mut pid = 0;
    if unsafe { GetNamedPipeServerProcessId(out.as_raw_handle(), &mut pid) } == 0
        || pid != parent
        || !same_executable(pid)
    {
        return Err(ERROR_ACCESS_DENIED);
    }
    let result = Trace::start();
    let status = result.as_ref().err().copied().unwrap_or(0);
    out.write_all(&status.to_le_bytes())
        .map_err(|_| ERROR_BROKEN_PIPE)?;
    let trace = result?;
    let mut buf = Vec::with_capacity(4096);
    loop {
        std::thread::sleep(Duration::from_millis(500));
        network::packet(trace.drain(), &mut buf);
        if out.write_all(&buf).is_err() {
            return Ok(());
        }
    }
}
pub enum Meter {
    Local(Trace),
    Remote(File),
    Service(File),
}
impl Meter {
    pub fn start(h: HWND) -> Result<Self, u32> {
        Self::automatic().or_else(|e| match e {
            ERROR_ACCESS_DENIED | ERROR_PRIVILEGE_NOT_HELD => launch(h).map(Self::Remote),
            _ => Err(e),
        })
    }
    pub fn automatic() -> Result<Self, u32> {
        let remote = service().map(Self::Service);
        if remote.is_ok() || std::env::args().any(|x| x == "--require-service") {
            return remote;
        }
        match Trace::start() {
            Ok(t) => Ok(Self::Local(t)),

            Err(e) => Err(e),
        }
    }
    pub fn drain(&mut self) -> Result<Bytes, u32> {
        match self {
            Self::Local(t) => Ok(t.drain()),
            Self::Service(pipe) | Self::Remote(pipe) => {
                let n = available(pipe)? as usize;
                let mut buf = vec![0; n.min(65520) / 20 * 20];
                pipe.read_exact(&mut buf).map_err(|_| ERROR_BROKEN_PIPE)?;
                Ok(decode(&buf))
            }
        }
    }
}
fn decode(data: &[u8]) -> Bytes {
    let mut out = Bytes::new();
    for entry in data.as_chunks::<20>().0 {
        let pid = u32::from_le_bytes(entry[..4].try_into().unwrap());
        if pid == 0 {
            continue;
        }
        let v = out.entry(pid).or_default();
        v.0 =
            v.0.saturating_add(u64::from_le_bytes(entry[4..12].try_into().unwrap()));
        v.1 =
            v.1.saturating_add(u64::from_le_bytes(entry[12..].try_into().unwrap()));
    }
    out
}
fn available(pipe: &File) -> Result<u32, u32> {
    let mut n = 0;
    if unsafe {
        PeekNamedPipe(
            pipe.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            &mut n,
            null_mut(),
        )
    } == 0
    {
        Err(problem())
    } else {
        Ok(n)
    }
}
fn launch(h: HWND) -> Result<File, u32> {
    unsafe {
        let pid = std::process::id();
        let name = wide(&pipe_name(pid));
        let handle = CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            65536,
            0,
            null(),
        );
        if handle == INVALID_HANDLE_VALUE {
            return Err(problem());
        }
        let mut pipe = File::from_raw_handle(handle);
        let path = std::env::current_exe().map_err(|_| ERROR_FILE_NOT_FOUND)?;
        let exe: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let args = wide(&format!("--network-helper={pid}"));
        let mut exec: SHELLEXECUTEINFOW = zeroed();
        exec.cbSize = size_of_val(&exec) as u32;
        exec.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        exec.hwnd = h;
        exec.lpVerb = w!("runas");
        exec.lpFile = exe.as_ptr();
        exec.lpParameters = args.as_ptr();
        exec.nShow = SW_HIDE;
        if ShellExecuteExW(&mut exec) == 0 {
            return Err(problem());
        }
        if exec.hProcess.is_null() {
            return Err(ERROR_INVALID_HANDLE);
        }
        let child = OwnedHandle::from_raw_handle(exec.hProcess);
        let started = Instant::now();
        while started.elapsed() < Duration::from_secs(5) {
            if available(&pipe).is_ok_and(|n| n >= 4) {
                let mut peer = 0;
                if GetNamedPipeClientProcessId(handle, &mut peer) == 0
                    || peer == 0
                    || peer != GetProcessId(child.as_raw_handle())
                {
                    return Err(ERROR_ACCESS_DENIED);
                }
                let mut bytes = [0; 4];
                pipe.read_exact(&mut bytes).map_err(|_| ERROR_BROKEN_PIPE)?;
                let status = u32::from_le_bytes(bytes);
                return if status == 0 { Ok(pipe) } else { Err(status) };
            }
            if WaitForSingleObject(child.as_raw_handle(), 25) == WAIT_OBJECT_0 {
                return Err(ERROR_BROKEN_PIPE);
            }
        }
        Err(ERROR_TIMEOUT)
    }
}
#[test]
fn combines_batches() {
    let mut data = vec![0; 20];
    for _ in 0..2 {
        data.extend(9u32.to_le_bytes());
        data.extend(100u64.to_le_bytes());
        data.extend(123u64.to_le_bytes());
    }
    assert_eq!(decode(&data), HashMap::from([(9, (200, 246))]));
    assert!(same_executable(std::process::id()));
}

pub fn loopback_check() -> std::io::Result<()> {
    let sock = std::net::UdpSocket::bind("127.0.0.1:0")?;
    sock.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut packet = [0; 1200];

    for _ in 0..100 {
        sock.send_to(&packet, sock.local_addr()?)?;
        sock.recv_from(&mut packet)?;
    }
    Ok(())
}
#[test]
fn local_pipe_lifecycle() {
    let name = format!("{}-fixture", pipe_name(std::process::id()));
    let server = unsafe {
        let h = CreateNamedPipeW(
            wide(&name).as_ptr(),
            PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_REJECT_REMOTE_CLIENTS,
            1,
            0,
            65536,
            0,
            null(),
        );
        assert_ne!(h, INVALID_HANDLE_VALUE);
        File::from_raw_handle(h)
    };
    let mut client = OpenOptions::new()
        .write(true)
        .security_qos_flags(SECURITY_ANONYMOUS)
        .open(name)
        .unwrap();
    let mut peer = 0;
    assert_ne!(
        unsafe { GetNamedPipeServerProcessId(client.as_raw_handle(), &mut peer) },
        0
    );
    assert_eq!(peer, std::process::id());
    assert_ne!(
        unsafe { GetNamedPipeClientProcessId(server.as_raw_handle(), &mut peer) },
        0
    );
    assert_eq!(peer, std::process::id());
    let mut meter = Meter::Remote(server);
    let mut data = 1234u32.to_le_bytes().to_vec();
    data.extend(250000u64.to_le_bytes());
    data.extend(500000u64.to_le_bytes());
    client.write_all(&data[..10]).unwrap();
    assert!(meter.drain().unwrap().is_empty());
    client.write_all(&data[10..]).unwrap();
    assert_eq!(meter.drain().unwrap()[&1234], (250000, 500000));
    client.write_all(&data).unwrap();
    let mut model = Model {
        network: Some(meter),
        sort: 5,
        ..Default::default()
    };
    let frame = Frame {
        rows: vec![
            Row {
                id: 1,
                ..Default::default()
            },
            Row {
                id: 1234,
                name: "sample".into(),
                born: 12,
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    model.accept(frame.clone(), 2000, String::new(), 1);
    assert!(model.net_ready);
    let first = model.matching()[0];
    assert_eq!(first.id, 1234);
    assert_eq!(model.net_mbps(first), 3.);
    assert_eq!(model.totals["sample"].bytes, Some(750000));
    model.accept(frame.clone(), 4000, String::new(), 1);
    assert_eq!(model.net_mbps(&model.frame.rows[1]), 0.);
    drop(client);
    model.accept(frame, 6000, String::new(), 1);
    assert!(!model.net_ready);
    assert!(model.network.is_none());
    assert_eq!(model.sort, 1);
}

fn service() -> Result<File, u32> {
    use windows_sys::Win32::System::Services::*;
    unsafe {
        let scm = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return Err(problem());
        }
        let svc = OpenServiceW(
            scm,
            wide("PulseNetwork").as_ptr(),
            SERVICE_START | SERVICE_QUERY_STATUS,
        );
        let err = problem();
        CloseServiceHandle(scm);
        if svc.is_null() {
            return Err(err);
        }
        let result = (|| {
            if StartServiceW(svc, 0, null()) == 0 && GetLastError() != ERROR_SERVICE_ALREADY_RUNNING
            {
                return Err(problem());
            }
            let mut retried = false;
            for _ in 0..100 {
                let mut status: SERVICE_STATUS_PROCESS = zeroed();
                let mut n = 0;
                if QueryServiceStatusEx(
                    svc,
                    SC_STATUS_PROCESS_INFO,
                    (&mut status as *mut SERVICE_STATUS_PROCESS).cast(),
                    size_of::<SERVICE_STATUS_PROCESS>() as u32,
                    &mut n,
                ) == 0
                {
                    return Err(problem());
                }
                if status.dwCurrentState == SERVICE_STOPPED {
                    if retried || StartServiceW(svc, 0, null()) == 0 {
                        return Err(ERROR_SERVICE_NOT_ACTIVE);
                    }
                    retried = true;
                    continue;
                }
                if status.dwCurrentState == SERVICE_RUNNING
                    && status.dwProcessId != 0
                    && let Ok(f) = OpenOptions::new()
                        .read(true)
                        .security_qos_flags(SECURITY_ANONYMOUS)
                        .open(network::CHANNEL)
                {
                    let mut pid = 0;
                    if GetNamedPipeServerProcessId(f.as_raw_handle(), &mut pid) == 0
                        || pid != status.dwProcessId
                    {
                        return Err(ERROR_ACCESS_DENIED);
                    }
                    for _ in 0..60 {
                        if available(&f)? >= 20 {
                            return Ok(f);
                        }
                        std::thread::sleep(Duration::from_millis(50))
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(50))
            }
            Err(ERROR_TIMEOUT)
        })();
        CloseServiceHandle(svc);
        result
    }
}
#[test]
fn counts_only() {
    let mut b = vec![255; 128];
    network::packet([(42, (50, 70))].into(), &mut b);
    assert_eq!(b.len(), 20);
    assert_eq!(decode(&b)[&42], (50, 70));
    network::packet(Bytes::new(), &mut b);
    assert_eq!(b, [0; 20]);
}

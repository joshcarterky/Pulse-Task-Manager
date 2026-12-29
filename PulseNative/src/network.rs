//! Session, local ETW byte counts. Never save the events or examine endpoint fields.
use super::*;
use std::sync::{Arc, Mutex};
use windows_sys::{Win32::System::Diagnostics::Etw::*, core::GUID};
const PROVIDER: GUID = GUID::from_u128(0x7dd42a49_5329_4832_8dfd_43d979153a88);
pub type Bytes = HashMap<u32, (u64, u64)>;
type Sink = Mutex<Bytes>;
fn record(id: u16, head: [u8; 8], counts: &mut Bytes) {
    let sent = match id {
        10 | 26 | 42 | 58 => true,
        11 | 27 | 43 | 59 => false,
        _ => return,
    };
    let pid = u32::from_le_bytes(head[..4].try_into().unwrap());
    let size = u32::from_le_bytes(head[4..].try_into().unwrap()) as u64;
    if pid == 0 {
        return;
    }
    let item = counts.entry(pid).or_default();
    if sent { item.1 += size } else { item.0 += size }
}
unsafe extern "system" fn consume(event: *mut EVENT_RECORD) {
    unsafe {
        let e = &*event;
        let g = e.EventHeader.ProviderId;
        if g.data1 != PROVIDER.data1
            || g.data2 != PROVIDER.data2
            || g.data3 != PROVIDER.data3
            || g.data4 != PROVIDER.data4
            || e.UserData.is_null()
            || e.UserDataLength < 8
            || e.UserContext.is_null()
        {
            return;
        }
        // The installed kernel network manifest starts these TCP/UDP events with PID and size.
        let head = std::ptr::read_unaligned(e.UserData.cast::<[u8; 8]>());
        if let Ok(mut table) = (&*e.UserContext.cast::<Sink>()).lock() {
            record(e.EventHeader.EventDescriptor.Id, head, &mut table)
        }
    }
}
pub struct Trace {
    session: CONTROLTRACE_HANDLE,
    consumer: Option<PROCESSTRACE_HANDLE>,
    props: Box<[u64; 256]>,
    bytes: Arc<Sink>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Trace {
    pub fn start() -> Result<Self, u32> {
        unsafe {
            let mut name = wide(&format!("PulseNative-usage-{}", std::process::id()));
            let mut props = Box::new([0u64; 256]);
            let p = &mut *props.as_mut_ptr().cast::<EVENT_TRACE_PROPERTIES>();
            p.Wnode.BufferSize = 2048;
            p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            p.Wnode.ClientContext = 1;
            p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING;
            p.BufferSize = 64;
            p.MinimumBuffers = 4;
            p.MaximumBuffers = 16;
            p.FlushTimer = 1;
            p.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
            let mut session = zeroed();
            let err = StartTraceW(&mut session, name.as_ptr(), p);
            if err != 0 {
                return Err(err);
            }
            let mut trace = Trace {
                session,
                props,
                consumer: None,
                worker: None,
                bytes: Arc::default(),
            };
            let err = EnableTraceEx2(session, &PROVIDER, 1, 4, 0, 0, 2000, null());
            if err != 0 {
                return Err(err);
            }
            let sink = trace.bytes.clone();
            let mut log: EVENT_TRACE_LOGFILEW = zeroed();
            log.LoggerName = name.as_mut_ptr();
            log.Anonymous1.ProcessTraceMode =
                PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            log.Anonymous2.EventRecordCallback = Some(consume);
            log.Context = Arc::as_ptr(&sink).cast_mut().cast();
            let consumer = OpenTraceW(&mut log);
            if consumer.Value == u64::MAX {
                return Err(GetLastError());
            }
            trace.consumer = Some(consumer);
            trace.worker = Some(
                std::thread::Builder::new()
                    .name("Pulse usage".into())
                    .spawn(move || {
                        ProcessTrace(&consumer, 1, null(), null());
                        drop(sink);
                    })
                    .map_err(|_| 8u32)?,
            );
            Ok(trace)
        }
    }
    pub fn drain(&self) -> Bytes {
        self.bytes
            .lock()
            .map(|mut m| std::mem::take(&mut *m))
            .unwrap_or_default()
    }
}
impl Drop for Trace {
    fn drop(&mut self) {
        unsafe {
            ControlTraceW(
                self.session,
                null(),
                self.props.as_mut_ptr().cast(),
                EVENT_TRACE_CONTROL_STOP,
            );
            if let Some(h) = self.consumer.take() {
                CloseTrace(h);
            }
            if let Some(w) = self.worker.take() {
                let _ = w.join();
            }
        }
    }
}
#[test]
fn byte_accounting() {
    let mut b = Bytes::new();
    for id in [10, 11, 26, 27, 42, 43, 58, 59, 100] {
        record(id, [7, 0, 0, 0, 50, 0, 0, 0], &mut b)
    }
    assert_eq!(b[&7], (200, 200));
}
#[test]
#[ignore = "local Windows loopback integration"]
fn local_transfer() {
    use std::net::UdpSocket;
    let t = Trace::start().expect("enable network events");
    let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
    let dst = sock.local_addr().unwrap();
    let mut buf = [0u8; 1200];
    for _ in 0..100 {
        sock.send_to(&buf, dst).unwrap();
        sock.recv_from(&mut buf).unwrap();
    }
    std::thread::sleep(std::time::Duration::from_millis(2200));
    let counts = t.drain();
    let pair = counts.get(&std::process::id()).copied().unwrap_or_default();
    println!("Test traffic {:?}, active PIDs {}", pair, counts.len());
    assert!(pair.0 >= 120000 && pair.1 >= 120000);
    drop(t);
}

use windows_sys::Win32::NetworkManagement::IpHelper::*;

// Windows owner tables have a DWORD row count followed by DWORD-aligned records.
// Keep only per-PID counts. A socket is not evidence of traffic.
#[derive(Default, Clone, Copy)]
pub struct Links {
    pub tcp: u32,
    pub local: u32,
    pub udp: u32,
}
#[derive(Default)]
pub struct Snapshot {
    pub links: HashMap<u32, Links>,
    pub partial: bool,
}
impl Snapshot {
    pub fn read() -> Self {
        let mut out = Self::default();
        for (af, tcp) in [(2, true), (23, true), (2, false), (23, false)] {
            if !out.read_family(af, tcp) {
                out.partial = true;
            }
        }
        out
    }
    fn read_family(&mut self, af: u32, tcp: bool) -> bool {
        let mut buf = vec![0u32; 4096];
        for _ in 0..3 {
            let mut size = (buf.len() * 4) as u32;
            let rc = unsafe {
                if tcp {
                    GetExtendedTcpTable(
                        buf.as_mut_ptr().cast(),
                        &mut size,
                        0,
                        af,
                        TCP_TABLE_OWNER_PID_CONNECTIONS,
                        0,
                    )
                } else {
                    GetExtendedUdpTable(
                        buf.as_mut_ptr().cast(),
                        &mut size,
                        0,
                        af,
                        UDP_TABLE_OWNER_PID,
                        0,
                    )
                }
            };
            if rc == ERROR_INSUFFICIENT_BUFFER && size <= 16_777_216 {
                buf.resize((size as usize).div_ceil(4) + 256, 0);
                continue;
            }
            if rc != 0 {
                return false;
            }
            let n = buf[0] as usize;
            macro_rules! rows {
                ($ty:ty) => {{
                    const {
                        assert!(align_of::<$ty>() == 4);
                    }
                    if n > (buf.len() * 4 - 4) / size_of::<$ty>() {
                        return false;
                    }
                    unsafe { std::slice::from_raw_parts(buf[1..].as_ptr().cast::<$ty>(), n) }
                }};
            }
            if tcp && af == 2 {
                for r in rows!(MIB_TCPROW_OWNER_PID) {
                    if r.dwState == 5 {
                        self.add(r.dwOwningPid, r.dwRemoteAddr.to_ne_bytes()[0] == 127)
                    }
                }
            } else if tcp {
                for r in rows!(MIB_TCP6ROW_OWNER_PID) {
                    if r.dwState == 5 {
                        let ip = std::net::Ipv6Addr::from(r.ucRemoteAddr);
                        self.add(
                            r.dwOwningPid,
                            ip.is_loopback()
                                || ip.to_ipv4_mapped().is_some_and(|v| v.is_loopback()),
                        )
                    }
                }
            } else if af == 2 {
                for r in rows!(MIB_UDPROW_OWNER_PID) {
                    self.links.entry(r.dwOwningPid).or_default().udp += 1;
                }
            } else {
                for r in rows!(MIB_UDP6ROW_OWNER_PID) {
                    self.links.entry(r.dwOwningPid).or_default().udp += 1;
                }
            }
            return true;
        }
        false
    }
    fn add(&mut self, id: u32, local: bool) {
        let links = self.links.entry(id).or_default();
        if local {
            links.local += 1
        } else {
            links.tcp += 1
        }
    }
}
pub fn rates(bytes: (u64, u64), dt: f64) -> [f64; 2] {
    let factor = 8. / 1_000_000. / dt.max(0.001);
    [bytes.0 as f64 * factor, bytes.1 as f64 * factor]
}
#[test]
fn local_connections() {
    use std::{
        io::{Read, Write},
        net::*,
    };
    for ip in ["127.0.0.1", "::1"] {
        let addr = SocketAddr::new(ip.parse().unwrap(), 0);
        let listener = TcpListener::bind(addr).unwrap();
        let mut tx = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut rx, _) = listener.accept().unwrap();
        tx.write_all(&[23; 1024]).unwrap();
        let mut payload = [0u8; 1024];
        rx.read_exact(&mut payload).unwrap();
        assert_eq!(payload, [23; 1024]);
        let udp = UdpSocket::bind(addr).unwrap();
        udp.send_to(&payload, udp.local_addr().unwrap()).unwrap();
        assert_eq!(udp.recv_from(&mut payload).unwrap().0, 1024);
        let snap = Snapshot::read();
        assert!(!snap.partial);
        let a = snap.links[&std::process::id()];
        assert!(a.local >= 2 && a.udp >= 1);
        println!(
            "Verified {ip} PID ownership, {} PIDs with sockets",
            snap.links.len()
        );
    }
    assert_eq!(rates((250000, 500000), 2.), [1., 2.]);
}

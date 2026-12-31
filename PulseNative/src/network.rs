use super::*;
#[path = "trace.rs"]
mod capture;
#[cfg(test)]
use capture::record;
pub use capture::{Bytes, CHANNEL, Trace, packet};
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
// Peer addresses are kept only for the current snapshot. A socket does not imply traffic.
#[derive(Default, Clone, Copy)]
pub struct Links {
    pub tcp: u32,
    pub local: u32,
    pub udp: u32,
}
#[derive(Default)]
pub struct Snapshot {
    pub peers: HashMap<u32, Vec<std::net::SocketAddr>>,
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
                        self.add(
                            r.dwOwningPid,
                            std::net::SocketAddr::from((
                                r.dwRemoteAddr.to_ne_bytes(),
                                u16::from_be(r.dwRemotePort as u16),
                            )),
                        )
                    }
                }
            } else if tcp {
                for r in rows!(MIB_TCP6ROW_OWNER_PID) {
                    if r.dwState == 5 {
                        let ip = std::net::Ipv6Addr::from(r.ucRemoteAddr);
                        self.add(
                            r.dwOwningPid,
                            std::net::SocketAddrV6::new(
                                ip,
                                u16::from_be(r.dwRemotePort as u16),
                                0,
                                r.dwRemoteScopeId,
                            )
                            .into(),
                        );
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
    fn add(&mut self, id: u32, addr: std::net::SocketAddr) {
        let local = addr.ip().to_canonical().is_loopback();
        let list = self.peers.entry(id).or_default();
        if list.len() < 64 {
            list.push(addr);
        }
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
        assert!(snap.peers[&std::process::id()].contains(&listener.local_addr().unwrap()));
        println!(
            "Verified {ip} PID ownership, {} PIDs with sockets",
            snap.links.len()
        );
    }
    assert_eq!(rates((250000, 500000), 2.), [1., 2.]);
}

use crate::counters;
use counters::Counters;
use std::{collections::HashMap, mem::zeroed, time::Instant};
use windows_sys::Win32::{
    Foundation::{CloseHandle, FILETIME},
    System::{SystemInformation::*, Threading::*},
};
#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(kind: u32, data: *mut u8, size: u32, length: *mut u32) -> i32;
}
#[derive(Clone, Default, Debug)]
pub struct Row {
    pub id: u32,
    pub cpu_ms: u64,
    pub total_io: u64,
    pub session: u32,
    pub threads: u32,
    pub handles: u32,
    pub priority: i32,
    pub parent: u32,
    pub born: u64,
    pub ram: u64,
    pub private: u64,
    pub cpu: f64,
    pub io: f64,
    pub gpu: f64,
    pub name: String,
    pub path: String,
}
#[derive(Clone, Default, Debug)]
pub struct Frame {
    pub cpu: f64,
    pub memory: f64,
    pub gpu: f64,
    pub disk: f64,
    pub down: f64,
    pub up: f64,
    pub total: u64,
    pub rows: Vec<Row>,
}
struct State {
    created: u64,
    cpu: u64,
    bytes: u64,
    name: String,
    path: String,
}
#[derive(Default)]
pub struct Engine {
    last: Option<(Instant, u64, u64)>,
    counters: Counters,
    snapshot: Vec<u64>,
    old: HashMap<u32, State>,
    next: HashMap<u32, State>,
    rows: Vec<Row>,
}
fn filetime(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
pub fn path_for(pid: u32, created: u64) -> Vec<u16> {
    // Verify identity before caching a path, even if the PID has already been reused.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return vec![];
        }
        let mut times = [FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        }; 4];
        let mut path = Vec::new();
        if GetProcessTimes(
            h,
            &mut times[0],
            &mut times[1],
            &mut times[2],
            &mut times[3],
        ) != 0
            && filetime(times[0]) == created
        {
            for n in [512, 32768] {
                path.resize(n, 0);
                let mut length = n as u32;
                if QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut length) != 0 {
                    path.truncate(length as usize);
                    path.shrink_to_fit();
                    break;
                }
                path.clear();
            }
        }
        CloseHandle(h);
        path
    }
}
fn percent(delta: u64, total: f64) -> f64 {
    if total <= 0. {
        f64::NAN
    } else {
        (delta as f64 * 100. / total).min(100.)
    }
}
fn read64(data: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(data[at..at + 8].try_into().unwrap())
}
impl Engine {
    fn processes(&mut self, dt: f64, cores: u32) -> Option<()> {
        let mut len = 0;
        for _ in 0..5 {
            let rc = unsafe {
                NtQuerySystemInformation(
                    5,
                    self.snapshot.as_mut_ptr().cast(),
                    (self.snapshot.len() * 8) as u32,
                    &mut len,
                )
            };
            if rc == 0 {
                break;
            }
            if rc as u32 != 0xc0000004 || len == 0 || len > 64 * 1024 * 1024 {
                return None;
            }
            self.snapshot.resize(len as usize / 8 + 16384, 0);
            len = 0;
        }
        if len == 0 || len as usize > self.snapshot.len() * 8 {
            return None;
        }
        // x64 SYSTEM_PROCESS_INFORMATION records. All offsets are checked against the returned extent.
        let buf = unsafe {
            std::slice::from_raw_parts(self.snapshot.as_ptr().cast::<u8>(), len as usize)
        };
        self.rows.clear();
        self.next.clear();
        let mut offset = 0;
        loop {
            let data = buf.get(offset..offset + 256)?;
            let step = u32::from_le_bytes(data[..4].try_into().ok()?) as usize;
            let id = u32::try_from(read64(data, 80)).ok()?;
            if id != 0 {
                let created = read64(data, 32);
                let ram = read64(data, 144);
                if created > 2650467743999999999 || ram > i64::MAX as u64 {
                    return None;
                }
                let ticks = read64(data, 40).checked_add(read64(data, 48))?;
                let bytes = read64(data, 232).checked_add(read64(data, 240))?;
                let (mut cpu, mut io) = (f64::NAN, f64::NAN);
                let state = if let Some(mut prev) =
                    self.old.remove(&id).filter(|p| p.created == created)
                {
                    cpu = percent(ticks.saturating_sub(prev.cpu), dt * 1e7 * cores as f64);
                    io = bytes.saturating_sub(prev.bytes) as f64 / 1048576. / dt;
                    prev.cpu = ticks;
                    prev.bytes = bytes;
                    prev
                } else {
                    let length = u16::from_le_bytes(data[56..58].try_into().ok()?) as usize;
                    let name = if length == 0 {
                        (if id == 4 {
                            "System".to_string()
                        } else {
                            format!("PID {id}")
                        })
                        .encode_utf16()
                        .collect()
                    } else {
                        let pos = (read64(data, 64) as usize).checked_sub(buf.as_ptr() as usize)?;
                        if length % 2 != 0 {
                            return None;
                        }
                        let raw = buf.get(pos..pos.checked_add(length)?)?;
                        let mut name: Vec<u16> = raw
                            .as_chunks::<2>()
                            .0
                            .iter()
                            .map(|x| u16::from_le_bytes([x[0], x[1]]))
                            .collect();
                        if name.len() >= 4
                            && String::from_utf16_lossy(&name[name.len() - 4..])
                                .eq_ignore_ascii_case(".exe")
                        {
                            name.truncate(name.len() - 4)
                        }
                        name
                    };
                    State {
                        created,
                        cpu: ticks,
                        bytes,
                        name: String::from_utf16_lossy(&name),
                        path: String::from_utf16_lossy(&path_for(id, created)),
                    }
                };
                self.rows.push(Row {
                    id,
                    cpu_ms: ticks / 10000,
                    total_io: bytes,
                    session: read64(data, 96).wrapping_shr(32) as u32,
                    handles: read64(data, 96) as u32,
                    threads: read64(data, 0).wrapping_shr(32) as u32,
                    priority: read64(data, 72) as i32,
                    parent: read64(data, 88) as u32,
                    born: created + 504911232000000000,
                    ram,
                    private: read64(data, 200), // x64 SYSTEM_PROCESS_INFORMATION.PrivatePageCount
                    cpu,
                    io,
                    gpu: *self.counters.pid.get(&id).unwrap_or(&f64::NAN),
                    name: state.name.clone(),
                    path: state.path.clone(),
                });
                if self.next.insert(id, state).is_some() {
                    return None;
                }
            }
            if step == 0 {
                break;
            }
            if step < 256 {
                return None;
            }
            offset += step;
        }
        if !self.next.contains_key(&std::process::id()) {
            return None;
        }
        std::mem::swap(&mut self.old, &mut self.next);
        Some(())
    }
    pub fn sample(&mut self, cores: u32) -> Option<Frame> {
        let now = Instant::now();
        let (idle, total, mem) = unsafe {
            let (mut i, mut k, mut u, mut m): (FILETIME, FILETIME, FILETIME, MEMORYSTATUSEX) =
                zeroed();
            m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            if GetSystemTimes(&mut i, &mut k, &mut u) == 0 || GlobalMemoryStatusEx(&mut m) == 0 {
                return None;
            }
            (filetime(i), filetime(k) + filetime(u), m)
        };
        let (dt, cpu) = match self.last.replace((now, idle, total)) {
            None => (1., f64::NAN),
            Some((t, i, v)) => {
                let all = total.saturating_sub(v);
                (
                    (now - t).as_secs_f64().max(1e-6),
                    percent(all.saturating_sub(idle.saturating_sub(i)), all as f64),
                )
            }
        };
        let (disk, gpu) = self.counters.sample();
        let (down, up) = self.counters.network(dt);
        self.processes(dt, cores)?;
        Some(Frame {
            cpu,
            memory: percent(mem.ullTotalPhys - mem.ullAvailPhys, mem.ullTotalPhys as f64),
            gpu,
            disk,
            down,
            up,
            total: mem.ullTotalPhys,
            rows: std::mem::take(&mut self.rows),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu() {
        assert_eq!(percent(10, 40.), 25.);
        assert!(percent(1, 0.).is_nan());
        assert_eq!(percent(20, 10.), 100.);
    }

    #[test]
    fn real_snapshot() {
        let mut e = Engine::default();
        let f = e.sample(1).unwrap();
        assert!(!f.rows.is_empty() && f.cpu.is_nan());
        std::thread::sleep(std::time::Duration::from_millis(500));
        let s = e.sample(1).unwrap();
        assert!((0.0..=100.).contains(&s.cpu));
        assert!(s.rows.iter().any(|r| r.id == std::process::id()
            && r.private > 0
            && !r.path.is_empty()
            && r.cpu.is_finite()));
    }
}

use std::{
    collections::HashMap,
    mem::zeroed,
    ptr::{null, null_mut},
    slice,
};
use windows_sys::{
    Win32::{NetworkManagement::IpHelper::*, System::Performance::*},
    core::w,
};

#[derive(Default)]
pub struct Counters {
    query: isize,
    disk: isize,
    gpu: isize,
    buf: Vec<u64>,
    pub pid: HashMap<u32, f64>,
    links: HashMap<u64, (u64, u64)>,
}
impl Drop for Counters {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}
fn split_pid(name: &[u16]) -> Option<(u32, &[u16])> {
    let s = name.strip_prefix(&[112, 105, 100, 95])?;
    let split = s.iter().position(|x| *x == 95)?;
    if split == 0 {
        return None;
    }
    let mut id = 0u32;
    for &c in &s[..split] {
        if !(48..=57).contains(&c) {
            return None;
        }
        id = id.checked_mul(10)?.checked_add((c - 48) as u32)?;
    }
    Some((id, &s[split..]))
}
impl Counters {
    pub fn network(&mut self, dt: f64) -> (f64, f64) {
        // GetIfTable2 allocates the records and reports the number following its header.
        unsafe {
            let mut table = null_mut();
            if GetIfTable2(&mut table) != 0 || table.is_null() {
                return (f64::NAN, f64::NAN);
            }
            let rows = slice::from_raw_parts(
                std::ptr::addr_of!((*table).Table).cast::<MIB_IF_ROW2>(),
                (*table).NumEntries as usize,
            );
            let (mut rx, mut tx) = (0., 0.);
            let mut next = HashMap::new();
            for r in rows {
                if r.OperStatus != 1 || r.Type == 24 {
                    continue;
                }
                let id = r.InterfaceLuid.Value;
                if let Some(&(a, b)) = self.links.get(&id) {
                    rx += r.InOctets.saturating_sub(a) as f64;
                    tx += r.OutOctets.saturating_sub(b) as f64;
                }
                next.insert(id, (r.InOctets, r.OutOctets));
            }
            FreeMibTable(table.cast());
            self.links = next;
            (rx * 8e-6 / dt, tx * 8e-6 / dt)
        }
    }
    pub fn sample(&mut self) -> (f64, f64) {
        self.pid.clear();
        let mut disk = f64::NAN;
        // One persistent query. Buffer is 8-byte aligned for PDH's item array.
        unsafe {
            if self.query == 0 {
                if PdhOpenQueryW(null(), 0, &mut self.query) != 0 {
                    return (disk, f64::NAN);
                }
                PdhAddEnglishCounterW(
                    self.query,
                    w!(r"\PhysicalDisk(_Total)\% Idle Time"),
                    0,
                    &mut self.disk,
                );
                PdhAddEnglishCounterW(
                    self.query,
                    w!(r"\GPU Engine(*)\Utilization Percentage"),
                    0,
                    &mut self.gpu,
                );
                self.buf.resize(8192, 0);
            }
            if PdhCollectQueryData(self.query) != 0 {
                return (disk, f64::NAN);
            }
            let mut v = zeroed();
            if self.disk != 0
                && PdhGetFormattedCounterValue(self.disk, PDH_FMT_DOUBLE, null_mut(), &mut v) == 0
                && v.CStatus <= 1
            {
                disk = (100. - v.Anonymous.doubleValue).clamp(0., 100.);
            }
            if self.gpu == 0 {
                return (disk, f64::NAN);
            }
            for _ in 0..4 {
                let mut size = (self.buf.len() * 8) as u32;
                let mut count = 0;
                let p = self.buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
                let rc = PdhGetFormattedCounterArrayW(
                    self.gpu,
                    PDH_FMT_DOUBLE,
                    &mut size,
                    &mut count,
                    p,
                );
                if rc == 0x800007d2 && size < 32 * 1024 * 1024 {
                    self.buf
                        .resize((self.buf.len() * 2).max(size as usize / 8 + 512), 0);
                    continue;
                }
                if rc != 0
                    || count as usize * size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
                        > self.buf.len() * 8
                {
                    break;
                }
                let mut engines: HashMap<&[u16], f64> = HashMap::new();
                let mut max = 0f64;
                for entry in slice::from_raw_parts(p, count as usize) {
                    if entry.FmtValue.CStatus > 1 {
                        continue;
                    }
                    let Some(offset) = (entry.szName as usize).checked_sub(p as usize) else {
                        continue;
                    };
                    if offset >= self.buf.len() * 8 || offset % 2 != 0 {
                        continue;
                    }
                    let name =
                        slice::from_raw_parts(entry.szName, (self.buf.len() * 8 - offset) / 2);
                    let Some(end) = name.iter().position(|x| *x == 0) else {
                        continue;
                    };
                    let Some((pid, key)) = split_pid(&name[..end]) else {
                        continue;
                    };
                    let value = entry.FmtValue.Anonymous.doubleValue.clamp(0., 100.);
                    let cur = self.pid.entry(pid).or_default();
                    *cur = cur.max(value);
                    if value > 0. {
                        let sum = engines.entry(key).or_default();
                        *sum += value;
                        max = max.max(*sum);
                    }
                }
                if !self.pid.is_empty() {
                    return (disk, max.min(100.));
                }
                break;
            }
        }
        (disk, f64::NAN)
    }
}
#[test]
fn pid_parser() {
    let input: Vec<_> = "pid_321_luid_1".encode_utf16().collect();
    assert_eq!(split_pid(&input).unwrap().0, 321);
    assert!(split_pid(&input[..6]).is_none());
    assert!(split_pid(&[0; 10]).is_none());
}

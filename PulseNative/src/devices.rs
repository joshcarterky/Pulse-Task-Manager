//! Additional series are sampled only while Performance is selected.
use super::*;
use std::collections::{BTreeMap, VecDeque};
use windows_sys::Win32::System::Performance::*;
#[derive(Default)]
pub struct Query {
    query: isize,
    counters: Vec<(usize, isize)>,
    buf: Vec<u64>,
}
impl Drop for Query {
    fn drop(&mut self) {
        if self.query != 0 {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}
pub type Readings = Vec<(usize, String, f64)>;
impl Query {
    pub fn read(&mut self) -> Readings {
        let mut data = vec![];
        unsafe {
            if self.query == 0 {
                if PdhOpenQueryW(null(), 0, &mut self.query) != 0 {
                    return data;
                }
                for (id, path) in [
                    (0, r"\Processor Information(*)\% Processor Time"),
                    (3, r"\PhysicalDisk(*)\% Idle Time"),
                    (2, r"\GPU Adapter Memory(*)\Dedicated Usage"),
                    (5, r"\GPU Adapter Memory(*)\Shared Usage"),
                    (6, r"\PhysicalDisk(*)\Disk Read Bytes/sec"),
                    (7, r"\PhysicalDisk(*)\Disk Write Bytes/sec"),
                ] {
                    let mut counter = 0;
                    if PdhAddEnglishCounterW(self.query, wide(path).as_ptr(), 0, &mut counter) == 0
                    {
                        self.counters.push((id, counter))
                    }
                }
                self.buf.resize(4096, 0);
            }
            if PdhCollectQueryData(self.query) != 0 {
                return data;
            }
            for &(kind, h) in &self.counters {
                for _ in 0..3 {
                    let mut bytes = (self.buf.len() * 8) as u32;
                    let mut count = 0;
                    let ptr = self.buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
                    let status = PdhGetFormattedCounterArrayW(
                        h,
                        PDH_FMT_DOUBLE,
                        &mut bytes,
                        &mut count,
                        ptr,
                    );
                    if status == 0x800007d2 && bytes < 4 * 1024 * 1024 {
                        self.buf
                            .resize((bytes as usize / 8 + 512).max(self.buf.len() * 2), 0);
                        continue;
                    }
                    if status != 0
                        || count as usize * size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
                            > self.buf.len() * 8
                    {
                        break;
                    }
                    for item in std::slice::from_raw_parts(ptr, count as usize) {
                        if item.FmtValue.CStatus > 1 {
                            continue;
                        }
                        let Some(off) = (item.szName as usize).checked_sub(ptr as usize) else {
                            continue;
                        };
                        if off >= self.buf.len() * 8 || off % 2 != 0 {
                            continue;
                        }
                        let name =
                            std::slice::from_raw_parts(item.szName, (self.buf.len() * 8 - off) / 2);
                        let Some(end) = name.iter().position(|x| *x == 0) else {
                            continue;
                        };
                        let name = String::from_utf16_lossy(&name[..end]);
                        if name.contains("_Total") {
                            continue;
                        }
                        let value = item.FmtValue.Anonymous.doubleValue;
                        if !value.is_finite() {
                            continue;
                        }
                        let value = match kind {
                            0 => value.clamp(0., 100.),
                            3 => (100. - value).clamp(0., 100.),
                            _ => value / 1048576.,
                        };
                        data.push((kind, name, value));
                    }
                    break;
                }
            }
        }
        data
    }
}
#[derive(Default)]
pub struct Charts {
    pub lines: BTreeMap<(usize, String), VecDeque<f64>>,
}
impl Charts {
    pub fn add(&mut self, mut points: Readings, f: &Frame) {
        points.push((4, "Download".into(), f.down));
        points.push((4, "Upload".into(), f.up));
        points.push((1, "In use".into(), f.memory));
        points.push((1, "Available".into(), 100. - f.memory));
        for s in self.lines.values_mut() {
            s.push_back(f64::NAN);
            if s.len() > 60 {
                s.pop_front();
            }
        }
        for (k, name, v) in points {
            let line = self.lines.entry((k, name)).or_default();
            if let Some(n) = line.back_mut() {
                *n = v
            } else {
                line.push_back(v)
            }
        }
        self.lines.retain(|_, v| v.iter().any(|n| n.is_finite()));
    }
}
pub fn draw(ui: &mut Ui, c: &mut Canvas, m: &mut Model, r: R) {
    let k = m.metric;
    let mut items: Vec<_> = m
        .charts
        .lines
        .iter()
        .filter(|((id, _), _)| *id == k || k == 2 && *id == 5 || k == 3 && *id >= 6)
        .collect();
    if k == 0 {
        items.sort_by_key(|((_, n), _)| {
            let (a, b) = n.split_once(',').unwrap_or(("0", n));
            (a.parse::<u32>().unwrap_or(0), b.parse::<u32>().unwrap_or(0))
        })
    }
    let n = items.len();
    let cols = if k == 0 {
        ((n as f64).sqrt().ceil() as i32).clamp(1, (r.2 / 115).max(1))
    } else if k == 3 {
        3
    } else {
        2
    };
    let rows = (n as i32 + cols - 1) / cols;
    let height = (r.3 / rows.max(1)).max(71);
    let mut plots = Vec::new();
    let mut gpus: Vec<&str> = Vec::new();
    for (i, ((id, name), line)) in items.iter().enumerate() {
        let label = match id {
            0 => format!("CPU {}", name.strip_prefix("0,").unwrap_or(name)),
            2 | 5 => {
                if !gpus.contains(&name.as_str()) {
                    gpus.push(name.as_str())
                }
                let ix = gpus.iter().position(|s| *s == name.as_str()).unwrap_or(0);
                format!(
                    "Adapter {ix} · {}",
                    if *id == 2 { "Dedicated" } else { "Shared" }
                )
            }
            3 => format!("Disk {name} · Active"),
            6 | 7 => format!("Disk {name} · {}", if *id == 6 { "Read" } else { "Write" }),
            _ => name.clone(),
        };
        let unit = match id {
            0 | 1 | 3 => "%",
            2 | 5 => " MiB",
            4 => " Mbps",
            _ => " MiB/s",
        };
        let max = if unit == "%" {
            100.
        } else {
            line.iter().copied().fold(1., f64::max)
        };
        let data: Vec<_> = line.iter().map(|v| v / max * 100.).collect();
        plots.push((
            i,
            label,
            num(
                *line.back().unwrap_or(&f64::NAN),
                unit,
                if unit == "%" { 0 } else { 1 },
            ),
            data,
        ));
    }
    ui.bar(c, m, r, 1, rows * height);
    let clip = c.clip(r);
    if n == 0 {
        c.text(r, "Waiting for Windows performance counters…", 15, DIM, 0)
    }
    for (i, label, val, v) in plots {
        let x = r.0 + (r.2 - 12) / cols * (i as i32 % cols);
        let y = r.1 + height * (i as i32 / cols) - m.y[1] as i32;
        if y + height < r.1 || y > r.1 + r.3 {
            continue;
        }
        let width = (r.2 - 12) / cols - 6;
        c.rect(R(x, y, width, height - 5), BG, LINE, 8);
        let right = if k == 0 { 43 } else { 104 };
        c.text(R(x + 7, y + 2, width - right - 8, 23), &label, 13, DIM, 1);
        c.center(R(x + width - right, y + 2, right, 23), &val, 13, INKS[k], 1);
        c.plot(
            R(x + 8, y + 29, width - 16, height - 44),
            &v,
            12.max(v.len()),
            INKS[k],
            false,
            None,
        );
    }
    c.restore(clip)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counters_on_this_pc() {
        let mut q = Query::default();
        q.read();
        std::thread::sleep(std::time::Duration::from_millis(750));
        let samples = q.read();
        let counts = [0, 2, 3, 5, 6, 7].map(|k| samples.iter().filter(|s| s.0 == k).count());
        println!("Counters [logical CPU, dedicated, disk active, shared, read, write] {counts:?}");
        assert!(counts[0] > 0 && counts[2] > 0);
        assert!(samples.iter().all(|p| p.2.is_finite() && p.2 >= 0.));
    }
    #[test]
    fn bounded_history() {
        let mut c = Charts::default();
        for n in 0..500 {
            c.add(vec![(0, "CPU".into(), n as f64)], &Frame::default())
        }
        assert!(c.lines.values().all(|line| line.len() == 60))
    }
}

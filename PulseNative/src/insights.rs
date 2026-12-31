use super::*;
use std::collections::VecDeque;
const MIB: u64 = 1 << 20;
const MINUTE: u64 = 60000;
const LIMIT: usize = 120;
pub const LABELS: [&str; 5] = ["CPU", "GPU", "I/O", "Network", "Memory gain"];
pub const UNITS: [&str; 5] = ["%", "%", " MiB/s", " Mbps", " MiB"];
pub const HIGH: [f64; 5] = [25., 70., 50., 50., 128.];

#[derive(Default)]
pub struct Track {
    pub transfer: Option<[u64; 2]>,
    ram: VecDeque<(u64, u64)>,
    pub growth: Option<(u64, u64)>,
    previous: Option<u64>,
    last: u64,
}
impl Track {
    fn update(&mut self, now: u64, ram: u64, bytes: Option<(u64, u64)>) {
        if let Some((down, up)) = bytes {
            let t = self.transfer.get_or_insert([0, 0]);
            t[0] = t[0].saturating_add(down);
            t[1] = t[1].saturating_add(up);
        }
        if now.saturating_sub(self.last) > 15000 {
            self.previous = None;
            self.ram.clear();
            self.growth = None;
        }
        self.last = now;
        if self
            .ram
            .back()
            .is_some_and(|(t, _)| now.saturating_sub(*t) < MINUTE)
        {
            return;
        }
        if self.ram.len() == 11 {
            self.ram.pop_front();
        }
        self.ram.push_back((now, ram));
        self.growth = None;
        if self.ram.len() < 11 {
            return;
        }
        let (start, first) = self.ram[0];
        let diff = ram.saturating_sub(first);
        let rises = self
            .ram
            .iter()
            .zip(self.ram.iter().skip(1))
            .filter(|(a, b)| b.1 > a.1 + MIB)
            .count();
        if diff >= 128 * MIB && diff >= first / 5 && rises >= 8 {
            self.growth = Some((diff, (now - start) / MINUTE))
        }
    }
}
pub struct Spike {
    pub key: Key,
    pub name: String,
    pub metric: usize,
    pub peak: f64,
    pub time: String,
    last: u64,
}
#[derive(Default)]
pub struct Tracker {
    pub tracks: HashMap<Key, Track>,
    pub spikes: VecDeque<Spike>,
    pub leaders: [Option<(Key, f64)>; 5],
}
impl Tracker {
    pub fn observe(
        &mut self,
        f: &Frame,
        now: u64,
        time: &str,
        rates: &HashMap<Key, [f64; 2]>,
        counts: Option<&network::Bytes>,
    ) {
        let mut leaders = [None; 5];
        for r in &f.rows {
            let k = key(r);
            let track = self.tracks.entry(k).or_default();
            track.update(
                now,
                r.private,
                counts.map(|map| map.get(&r.id).copied().unwrap_or_default()),
            );
            let gain = r
                .private
                .saturating_sub(track.previous.replace(r.private).unwrap_or(r.private))
                as f64
                / MIB as f64;
            let net = rates.get(&k).map_or(0., |v| v[0] + v[1]);
            for (i, v) in [r.cpu, r.gpu, r.io, net, gain].into_iter().enumerate() {
                if v.is_finite() && v > leaders[i].map_or(0., |(_, p)| p) {
                    leaders[i] = Some((r, v))
                }
            }
        }
        self.tracks.retain(|_, v| v.last == now);
        self.leaders = leaders.map(|x| x.map(|(r, v)| (key(r), v)));
        for (metric, item) in leaders.into_iter().enumerate() {
            let Some((r, v)) = item else { continue };
            if v < HIGH[metric] {
                continue;
            }
            let k = key(r);
            if let Some(s) = self
                .spikes
                .iter_mut()
                .find(|s| s.metric == metric && s.key == k && now.saturating_sub(s.last) <= 15000)
            {
                s.last = now;
                if v > s.peak {
                    s.peak = v;
                    s.time = time.into()
                }
                continue;
            }
            if self.spikes.len() >= LIMIT {
                self.spikes.pop_back();
            }
            self.spikes.push_front(Spike {
                key: k,
                name: r.name.clone(),
                metric,
                peak: v,
                time: time.into(),
                last: now,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn growth_requires_sustained_samples() {
        let mut t = Track::default();
        for i in 0..=120 {
            t.update(i * 5000, (200 + i * 2) * MIB, None)
        }
        assert_eq!(t.growth, Some((240 * MIB, 10)));
        t.update(700000, 500 * MIB, None);
        assert_eq!(t.growth, None);
        for i in 0..=120 {
            t.update(705000 + i * 5000, 900 * MIB, None)
        }
        assert_eq!(t.growth, None);
    }
    #[test]
    fn memory_jump_and_transfer_peaks() {
        let mut t = Tracker::default();
        let mut f = Frame {
            rows: vec![Row {
                id: 7,
                born: 1,
                private: 300 * MIB,
                ..Default::default()
            }],
            ..Default::default()
        };
        t.observe(&f, 1000, "start", &HashMap::new(), None);
        assert!(t.spikes.is_empty());
        f.rows[0].private += 200 * MIB;
        t.observe(
            &f,
            2000,
            "peak",
            &HashMap::from([((7, 1), [3., 60.])]),
            None,
        );
        assert_eq!(t.spikes.len(), 2);
        assert_eq!(t.spikes[0].peak, 200.);
        assert_eq!(t.spikes[1].peak, 63.);
        assert!(t.tracks[&(7, 1)].growth.is_none());
    }
    #[test]
    fn bounded_history_survives_exit_without_pid_aliasing() {
        let mut t = Tracker::default();
        let mut f = Frame {
            rows: vec![Row {
                id: 7,
                born: 1,
                cpu: 30.,
                ..Default::default()
            }],
            ..Default::default()
        };
        let rates = HashMap::new();
        let counts = HashMap::from([(7, (100, 30))]);
        t.observe(&f, 10, "A", &rates, Some(&counts));
        f.rows[0].cpu = 80.;
        t.observe(&f, 1000, "B", &rates, Some(&counts));
        assert_eq!(t.tracks[&(7, 1)].transfer, Some([200, 60]));
        assert_eq!(t.spikes.len(), 1);
        assert_eq!(t.spikes[0].time, "B");
        for i in 2..200 {
            f.rows[0].born = i;
            t.observe(&f, i * 1000, "C", &rates, None)
        }
        assert_eq!(t.tracks.len(), 1);
        assert_eq!(t.tracks[&(7, 199)].transfer, None);
        t.observe(&Frame::default(), 210000, "D", &rates, None);
        assert!(t.tracks.is_empty());
        assert_eq!(t.spikes.len(), LIMIT);
    }
}

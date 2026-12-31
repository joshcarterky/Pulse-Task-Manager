use super::*;
pub const TOP_HEIGHT: i32 = 22;
pub const ROW_HEIGHT: i32 = 46;
#[derive(Default)]
pub struct Ui {
    pub hits: Vec<(R, Action)>,
    pub scrolls: Vec<(R, usize)>,
    pub hover: Option<(i32, i32)>,
    pub edit: R,
    pub focus: Option<usize>,
    pub bars: Vec<(R, usize, i32, i32)>,
}
impl Ui {
    pub fn hit(&self, x: i32, y: i32) -> Option<usize> {
        self.hits.iter().rposition(|(r, _)| r.has(x, y))
    }
    pub fn hot(&self, r: R) -> bool {
        self.hover.is_some_and(|(x, y)| r.has(x, y))
    }
    pub fn btn(&mut self, c: &mut Canvas, r: R, name: &str, color: u32, bg: u32, a: Action) {
        let color2 = if self.hot(r) || self.focus == Some(self.hits.len()) {
            HOVER
        } else {
            bg
        };
        let stroke = if bg == SELECTED {
            CYAN
        } else if bg == BTN {
            LINE
        } else {
            color2
        };
        c.rect(r, color2, stroke, 4);
        let color = if bg == BTN && matches!(color, PURPLE | MINT | ORANGE | CYAN) {
            FG
        } else {
            color
        };
        c.center(r.pad(2), name, 14, color, 1);
        self.hits.push((r, a))
    }
    pub fn bar(&mut self, c: &mut Canvas, m: &mut Model, r: R, id: usize, height: i32) {
        m.limit[id] = (height - r.3).max(0) as usize;
        m.y[id] = m.y[id].min(m.limit[id]);
        self.scrolls.push((r, id));
        if m.limit[id] > 0 {
            let h = (r.3 * r.3 / height).max(20).min(r.3);
            let dy = (r.3 - h) * m.y[id] as i32 / m.limit[id] as i32;
            let b = R(r.0 + r.2 - 10, r.1, 10, r.3);
            c.rect(R(b.0 + 1, b.1 + dy, 7, h), 0x56616b, 0x56616b, 4);
            self.bars.push((b, id, dy, h));
            self.hits.push((b, Action::Scroll(id)))
        }
    }
    pub fn draw(&mut self, c: &mut Canvas, m: &mut Model, w: i32, h: i32, cores: u32) {
        self.hits.clear();
        self.scrolls.clear();
        self.bars.clear();
        self.edit = R::default();
        c.fill(R(0, 0, w, h), BG);
        if m.compact {
            self.btn(
                c,
                R(w - 108, 10, 96, 30),
                "Full view",
                FG,
                BTN,
                Action::Compact,
            );
            self.btn(
                c,
                R(w - 192, 10, 78, 30),
                if m.paused { "Resume" } else { "Pause" },
                FG,
                BTN,
                Action::Pause,
            );
            c.text(
                R(14, 10, w - 210, 30),
                if m.paused {
                    "Paused"
                } else if m.error {
                    "Update failed"
                } else {
                    live_label(RATES[m.rate])
                },
                13,
                MINT,
                0,
            );
            let f = &m.frame;
            let bh = (h - 80) / 5;
            for (i, v) in [f.cpu, f.memory, f.gpu, f.disk, f.down]
                .into_iter()
                .enumerate()
            {
                let y = 47 + i as i32 * bh;
                c.fill(R(12, y, w - 24, 1), LINE);
                c.text(
                    R(14, y, 75, bh),
                    if i == 4 { "Down ↓" } else { METRICS[i] },
                    14,
                    FG,
                    1,
                );
                let mut values: Vec<_> = m
                    .history
                    .iter()
                    .rev()
                    .take(60)
                    .map(|s| s.values[i])
                    .collect();
                values.reverse();
                if i == 4 {
                    let peak = values.iter().copied().fold(1., f64::max);
                    for n in &mut values {
                        *n = 100. * *n / peak;
                    }
                }
                c.plot(
                    R(95, y + 6, w - 208, bh - 12),
                    &values,
                    60,
                    INKS[i],
                    false,
                    None,
                );
                c.right(
                    R(w - 110, y, 96, bh),
                    &if i == 4 { num(v, " Mbps", 1) } else { pct(v) },
                    15,
                    FG,
                    1,
                );
            }
            c.text(
                R(14, h - 32, w - 28, 28),
                &format!("Upload ↑ {}     ·     {}", num(f.up, " Mbps", 1), m.time),
                12,
                DIM,
                0,
            );
            if let Some((r, _)) = self.focus.and_then(|i| self.hits.get(i)) {
                unsafe {
                    DrawFocusRect(c.dc, &c.raw(r.pad(2)));
                }
            }
            return;
        }
        if m.page == 0 {
            self.btn(
                c,
                R(w - 310, 20, 112, 36),
                "Compact",
                FG,
                BTN,
                Action::Compact,
            );
        }
        c.fill(R(0, 0, 177, h), SIDE);
        c.fill(R(177, 0, 1, h), LINE);
        c.brand(R(19, 22, 32, 32));
        c.text(R(59, 6, 110, 64), "Pulse", 23, FG, 1);
        let icons = [
            "\u{e80f}", "\u{ecaa}", "\u{e81c}", "\u{e9d9}", "\u{e823}", "\u{e7e8}", "\u{e716}",
            "\u{e9d5}", "\u{e713}", "\u{e713}", "\u{e968}", "\u{e9ce}",
        ];
        let step = 47.min((h - 186) / 12);
        for (index, i) in [0, 11, 1, 2, 3, 10, 4, 5, 6, 7, 8, 9]
            .into_iter()
            .enumerate()
        {
            let r = R(9, 76 + index as i32 * step, 159, step - 3);
            let active = m.page == i;
            if active || self.hot(r) {
                let bg = if self.hot(r) { HOVER } else { BTN };
                c.rect(r, bg, bg, 4);
            }
            if active {
                c.fill(R(r.0, r.1 + 7, 3, r.3 - 14), CYAN);
            }
            c.text(
                R(24, r.1, 27, r.3),
                icons[i],
                17,
                if active { CYAN } else { DIM },
                2,
            );
            c.text(R(53, r.1, 113, r.3), TITLES[i], 15, FG, u8::from(active));
            self.hits.push((r, Action::Page(i)));
        }
        self.btn(
            c,
            R(13, h - 91, 151, 40),
            if m.paused {
                "Resume updates"
            } else {
                "Pause updates"
            },
            FG,
            BTN,
            Action::Pause,
        );
        if m.monitor_only && h >= 770 {
            c.text(R(22, h - 128, 144, 30), "Monitor only", 13, CYAN, 1);
        }
        if matches!(m.update, updates::Status::Available(_)) {
            self.btn(
                c,
                R(13, h - 46, 151, 34),
                "Update ready",
                MINT,
                BTN,
                Action::Page(9),
            );
        } else {
            c.text(
                R(23, h - 48, 150, 32),
                concat!("Version ", env!("CARGO_PKG_VERSION")),
                12,
                DIM,
                0,
            );
        }
        c.text(
            R(202, 6, 208, 64),
            if m.inspector.is_some() {
                "Inspector"
            } else {
                TITLES[m.page]
            },
            24,
            FG,
            1,
        );
        let x = if m.page == 3 { 420 } else { 390 };
        let (msg, col) = if m.paused {
            ("Ⅱ   Paused", MINT)
        } else if m.error {
            ("Update failed", ORANGE)
        } else if m.time.is_empty() {
            ("Connecting…", MINT)
        } else if !m.frame.cpu.is_finite() {
            ("Starting counters…", MINT)
        } else {
            (live_label(RATES[m.rate]), MINT)
        };
        c.text(R(x, 6, 182, 64), msg, 13, col, 0);
        c.text(
            R(w - 179, 6, 161, 64),
            &format!("{} processes   ·   {}", m.frame.rows.len(), m.time),
            12,
            DIM,
            0,
        );
        if m.inspector.is_some() {
            self.inspect_view(c, m, w, h);
            if let Some((r, _)) = self.focus.and_then(|i| self.hits.get(i)) {
                unsafe {
                    DrawFocusRect(c.dc, &c.raw(r.pad(2)));
                }
            }
            return;
        }
        if m.page == 5 && m.boot.is_none() {
            self.btn(
                c,
                R(w - 365, 20, 171, 36),
                "Read sign-in log…",
                CYAN,
                BTN,
                Action::BootLog,
            );
        }
        if m.page == 4 {
            self.btn(
                c,
                R(w - 359, 20, 165, 36),
                if m.saved.is_some() {
                    "Live session"
                } else {
                    "Saved sessions"
                },
                CYAN,
                BTN,
                Action::Saved,
            );
        } else if m.page == 10 {
            self.btn(
                c,
                R(w - 365, 20, 171, 36),
                "Windows data usage",
                CYAN,
                BTN,
                Action::Open("ms-settings:datausage"),
            );
        }
        if m.page == 1 || m.page == 7 {
            self.btn(
                c,
                R(w - 337, 20, 139, 36),
                "Run new task",
                CYAN,
                BTN,
                Action::NewTask,
            )
        }
        match m.page {
            0 | 1 => self.overview(c, m, w, h, cores),
            2 | 3 => self.history(c, m, w, h),
            9 => self.settings(c, m, w, h),
            11 => self.insights_view(c, m, w, h),
            _ => self.more(c, m, w, h),
        }
        if let Some((r, _)) = self.focus.and_then(|i| self.hits.get(i)) {
            unsafe {
                DrawFocusRect(c.dc, &c.raw(r.pad(2)));
            }
        }
    }
    fn overview(&mut self, c: &mut Canvas, m: &mut Model, w: i32, h: i32, cores: u32) {
        let tree = m.tree && m.page == 1 && m.query.trim().is_empty();
        let grouped = m.layout.grouped && !tree && m.query.trim().is_empty();
        let big = m.page == 0;
        let tw = w - 210;
        let f = &m.frame;
        let notes = [
            format!("{cores} logical processors"),
            format!(
                "{} of {}",
                num(f.total as f64 * f.memory / 107374182400., "", 1),
                num(f.total as f64 / 1073741824., " GB", 0)
            ),
            if f.gpu.is_finite() {
                "Busiest engine"
            } else {
                "No reading yet"
            }
            .into(),
            if f.disk.is_finite() {
                "Average active time"
            } else {
                "No reading yet"
            }
            .into(),
        ];
        let recent: Vec<_> = m
            .history
            .iter()
            .rev()
            .take(60)
            .rev()
            .map(|s| s.values)
            .collect();
        let strip_height = if big { 134 } else { 63 };
        c.card(R(200, 76, tw - 12, strip_height));
        for (i, v) in [f.cpu, f.memory, f.gpu, f.disk].iter().enumerate() {
            let edge = |n: usize| 200 + (tw - 12) * n as i32 / 4;
            let x = edge(i);
            let sz = edge(i + 1) - x;
            let bounds = R(x, 76, sz, strip_height);
            self.hits.push((bounds, Action::Metric(i)));
            if self.hot(bounds) {
                c.fill(bounds.pad(3), BTN);
            }
            if i > 0 {
                c.fill(R(x, 89, 1, strip_height - 26), LINE);
            }
            if big {
                c.text(
                    R(x + 14, 86, 25, 30),
                    ["\u{e950}", "\u{e964}", "\u{e7f4}", "\u{eda2}"][i],
                    16,
                    INKS[i],
                    2,
                );
                c.text(R(x + 37, 86, sz - 111, 30), METRICS[i], 15, FG, 1);
                c.right(R(x + sz - 74, 84, 60, 34), &pct(*v), 21, FG, 1);
                c.text(R(x + 14, 116, sz - 28, 22), &notes[i], 13, DIM, 0);
                c.plot(
                    R(x + 13, 146, sz - 27, 50),
                    &recent.iter().map(|s| s[i]).collect::<Vec<_>>(),
                    recent.len().max(12),
                    INKS[i],
                    false,
                    None,
                );
            } else {
                let a = (sz - 22) * 5 / 9;
                c.text(R(x + 11, 77, a, 60), METRICS[i], 15, DIM, 1);
                c.right(R(x + 11 + a, 77, sz - 22 - a, 60), &pct(*v), 19, FG, 1)
            }
        }
        let y = if big { 222 } else { 151 };
        let ww = tw * 7 / 10 - 12;
        let hh = h - y - 20;
        let sx = 212 + ww;
        let sw = w - sx - 22;
        c.card(R(200, y, ww, hh));
        let inner = ww - 26;
        let row_h = if big { TOP_HEIGHT } else { ROW_HEIGHT };
        c.text(
            R(213, y + 8, 115, 38),
            if big { "Top 20 apps" } else { "Processes" },
            17,
            FG,
            1,
        );
        let mut sx2 = if big { 338 } else { 323 };
        if !big {
            self.btn(
                c,
                R(sx2, y + 9, 82, 36),
                if m.tree { "List view" } else { "Tree view" },
                FG,
                BTN,
                Action::Tree,
            );
            sx2 += 88;
        }
        self.search(c, R(sx2, y + 9, ww + 97 - sx2, 36));
        self.btn(
            c,
            R(ww + 104, y + 9, 82, 36),
            "Columns",
            FG,
            BTN,
            Action::Columns,
        );
        let color = CYAN;
        let online = m.network.is_some() || m.net_ready || m.net_pending;
        let edges = m.layout.edges(inner - 12);
        let col = |i: usize| edges[i];
        for (i, &title) in dashboard::HEADERS.iter().enumerate() {
            if m.layout.widths[i] == 0 {
                continue;
            }
            let name = if i == 3 && col(i + 1) - col(i) < 84 {
                "I/O"
            } else {
                title
            };
            let r = R(col(i) + 3, y + 49, col(i + 1) - col(i) - 6, 30);
            let mut s = name.to_string();
            if m.sort == i {
                s += if m.reverse { " ↑" } else { " ↓" }
            }
            if self.hot(r) {
                c.fill(r, HOVER);
            }
            let ink = if m.sort == i { color } else { DIM };
            if i == 0 {
                c.text(R(r.0 + 4, r.1, r.2 - 4, r.3), &s, 13, ink, 1);
            } else {
                c.right(R(r.0, r.1, r.2 - 3, r.3), &s, 13, ink, 1);
            }
            self.hits.push((r, Action::Sort(i)));
        }
        for i in 0..5 {
            if m.layout.widths[i] != 0
                && let Some(j) = (i + 1..6).find(|j| m.layout.widths[*j] != 0)
            {
                c.fill(R(col(j), y + 56, 1, 16), LINE);
                self.hits.push((
                    R(col(j) - 4, y + 49, 9, 30),
                    Action::Resize(i, j, inner - 12),
                ));
            }
        }
        c.fill(R(213, y + 80, inner, 1), LINE);
        let area = R(213, y + 82, inner, hh - 91);
        let rows = dashboard::lines(m);
        let count = rows.len();
        let scroll = m.y[0].min((count as i32 * row_h - area.3).max(0) as usize);
        let selected = if big {
            None
        } else {
            rows.iter()
                .find(|l| (!grouped || l.n == 0) && m.selected.is_none_or(|k| key(l.row) == k))
                .map(|l| l.row.clone())
        };
        let clip = c.clip(area);
        if count == 0 {
            c.text(
                R(213, area.1, inner, 32),
                "No matching processes",
                15,
                DIM,
                0,
            )
        }
        for (i, l) in rows
            .iter()
            .enumerate()
            .skip(scroll / row_h as usize)
            .take((area.3 / row_h + 2) as usize)
        {
            let e = l.row;
            let yy = area.1 + i as i32 * row_h - scroll as i32;
            let r = R(213, yy, inner - 12, row_h);
            let top = yy.max(area.1);
            let hit = R(r.0, top, r.2, (yy + row_h).min(area.1 + area.3) - top);
            if hit.3 <= 0 {
                continue;
            }
            let header = grouped && l.n > 0;
            let hot = self.hot(hit);
            let active = !header && selected.as_ref().is_some_and(|s| key(s) == key(e));
            if hot || active {
                c.fill(r, if hot { HOVER } else { SELECTED })
            }
            self.hits.push((
                hit,
                if header {
                    Action::Expand(key(e))
                } else {
                    Action::Select(key(e))
                },
            ));
            let shift = if tree || header || l.depth > 0 {
                18 + l.depth.min(3) as i32 * 12
            } else {
                0
            };
            if l.n > 0 {
                let arrow = R(213 + shift - 18, hit.1, 20, hit.3);
                c.center(
                    arrow,
                    if m.expanded.contains(&key(e)) {
                        "−"
                    } else {
                        "+"
                    },
                    16,
                    CYAN,
                    1,
                );
                self.hits.push((arrow, Action::Expand(key(e))));
            }
            let size = if big { 16 } else { 20 };
            c.app_icon(R(217 + shift, yy + (row_h - size) / 2, size, size), e);
            let left = 223 + shift + size;
            let badge = if header { 28 } else { 0 };
            c.text(
                R(
                    left,
                    if big { yy } else { yy + 3 },
                    col(1) - left - badge - 2,
                    if big { row_h } else { 21 },
                ),
                friendly(&e.name),
                if big { 13 } else { 14 },
                FG,
                u8::from(header || !big),
            );
            if header {
                c.right(
                    R(col(1) - 30, yy, 27, row_h),
                    &format!("×{}", l.n),
                    12,
                    CYAN,
                    0,
                );
            }
            if !big {
                let note = if header {
                    "Group totals · peak GPU".into()
                } else if tree && l.n > 0 {
                    format!("PID {} · {} children", e.id, l.n)
                } else {
                    format!("PID {} · {}", e.id, category(e))
                };
                c.text(
                    R(left, yy + 23, col(1) - left - badge - 2, 18),
                    &note,
                    12,
                    DIM,
                    0,
                );
            }
            for (j, &v) in l.values.iter().enumerate() {
                let k = j + 1;
                if m.layout.widths[k] == 0 {
                    continue;
                }
                let width = col(k + 1) - col(k);
                let level = dashboard::intensity(j, v, m.frame.total);
                if m.layout.heat && !hot && !active && level > 0.02 {
                    let tint = if level > 0.75 {
                        0x51402d
                    } else if level > 0.35 {
                        0x254154
                    } else if level > 0.1 {
                        0x213441
                    } else {
                        0x1e2931
                    };
                    c.fill(R(col(k) + 1, yy + 1, width - 2, row_h - 2), tint);
                }
                let text = match j {
                    0 | 3 => num(v, "%", 1),
                    1 => mb(v as u64),
                    2 => num(v, "", 2),
                    _ if v.is_finite() => speed(v),
                    _ => "—".into(),
                };
                c.right(
                    R(col(k), yy, width - 6, row_h),
                    &text,
                    13,
                    if j == 4 && v > 0. {
                        MINT
                    } else if m.sort == k {
                        color
                    } else {
                        FG
                    },
                    u8::from(m.sort == k),
                );
            }
        }
        self.bar(c, m, area, 0, count as i32 * row_h);
        let f = &m.frame;
        c.restore(clip);
        if big {
            let split = (hh + 12) * 3 / 5 - 12;
            c.card(R(sx, y, sw, split));
            let x = sx + 17;
            let sz = sw - 34;
            c.text(R(x, y + 17, sz, 32), "Network", 17, FG, 1);
            self.btn(
                c,
                R(x + sz - 103, y + 15, 103, 34),
                if online { "App usage" } else { "Enable rates" },
                MINT,
                BTN,
                if online {
                    Action::Page(10)
                } else {
                    Action::Network
                },
            );
            c.text(
                R(x, y + 49, sz, 42),
                &format!("↓ {}    ↑ {}", num(f.down, "", 1), num(f.up, " Mbps", 1)),
                17,
                FG,
                1,
            );
            let peak = recent.iter().map(|v| v[4]).fold(0., f64::max);
            c.plot(
                R(x, y + 92, sz, split - 139),
                &recent
                    .iter()
                    .map(|v| 100. * v[4] / peak.max(0.001))
                    .collect::<Vec<_>>(),
                recent.len().max(12),
                MINT,
                true,
                None,
            );
            c.text(
                R(x, y + split - 49, sz, 32),
                &if m.net_pending {
                    "Starting app speeds…".into()
                } else if !online {
                    "App speeds off · Enable rates".into()
                } else if !m.net_ready {
                    "Measuring app speeds…".into()
                } else {
                    format!("Peak download  {}", num(peak, " Mbps", 1))
                },
                13,
                DIM,
                0,
            );
            let sy = y + split + 12;
            let sh = h - sy - 20;
            c.card(R(sx, sy, sw, sh));
            c.text(R(x, sy + 6, sz, 29), "System activity", 16, FG, 1);
            let line = ((sh - 79) / 3).min(32);
            for (i, (label, value)) in [
                ("Processes", f.rows.len().to_string()),
                (
                    "Free memory",
                    num(
                        f.total as f64 * (1. - f.memory / 100.) / 1073741824.,
                        " GB",
                        1,
                    ),
                ),
                ("Peak CPU", pct(m.peak)),
            ]
            .iter()
            .enumerate()
            {
                let top = sy + 34 + i as i32 * line;
                c.text(R(x, top, sz - 85, line), label, 13, DIM, 0);
                c.right(R(x + sz - 85, top, 85, line), value, 13, FG, 1);
            }
            self.btn(
                c,
                R(x, h - 62, sz, 32),
                "CPU history",
                FG,
                BTN,
                Action::Page(2),
            )
        } else {
            if selected.is_some() {
                m.selected = selected.as_ref().map(key);
            }
            c.card(R(sx, y, sw, hh));
            let x = sx + 17;
            let sz = sw - 34;
            if let Some(e) = selected {
                self.btn(
                    c,
                    R(x + 3, h - 168, sz - 6, 36),
                    "Inspect process",
                    CYAN,
                    BTN,
                    Action::Inspect(key(&e)),
                );
                let area = R(x, y + 17, sz, hh - 168);
                let desc = format!("{}\n\n{}", dashboard::insight(m, &e), explain(&e.name));
                let path = if e.path.is_empty() {
                    "Location unavailable"
                } else {
                    &e.path
                };
                let dh = c.label(
                    R(x, 0, sz - 12, 1000),
                    &desc,
                    15,
                    DIM,
                    0,
                    DT_CALCRECT | DT_WORDBREAK,
                );
                let ph = c.label(
                    R(x, 0, sz - 12, 1000),
                    path,
                    13,
                    DIM,
                    0,
                    DT_CALCRECT | DT_WORDBREAK | DT_EDITCONTROL,
                );
                self.bar(c, m, area, 1, 201 + dh + ph);
                let clip = c.clip(area);
                let y = area.1 - m.y[1] as i32;
                c.app_icon(R(x + 8, y + 6, 32, 32), &e);
                c.text(R(x + 48, y, sz - 60, 26), friendly(&e.name), 20, FG, 1);
                c.text(
                    R(x + 48, y + 26, sz - 60, 19),
                    &format!("PID {}", e.id),
                    13,
                    DIM,
                    0,
                );
                c.text(
                    R(x, y + 65, sz - 12, 23),
                    &format!("CPU     {}", num(e.cpu, "%", 1)),
                    17,
                    PURPLE,
                    1,
                );
                c.text(
                    R(x, y + 88, sz - 12, 22),
                    &format!("Memory     {}", mb(e.ram)),
                    16,
                    FG,
                    0,
                );
                c.text(R(x, y + 128, sz - 12, 22), "Usage and purpose", 16, FG, 1);
                c.label(
                    R(x, y + 150, sz - 12, dh + 2),
                    &desc,
                    15,
                    DIM,
                    0,
                    DT_WORDBREAK,
                );
                c.text(R(x, y + 166 + dh, sz - 12, 22), "File location", 15, FG, 1);
                c.label(
                    R(x, y + 188 + dh, sz - 12, ph + 4),
                    path,
                    13,
                    DIM,
                    0,
                    DT_WORDBREAK | DT_EDITCONTROL,
                );
                c.restore(clip);
                for (i, enabled) in [!e.path.is_empty(), !m.monitor_only && system::can_close(&e)]
                    .into_iter()
                    .enumerate()
                {
                    let r = R(x + 3, h - 124 + i as i32 * 45, sz - 6, 39);
                    let name = if i == 0 {
                        "Show in folder"
                    } else {
                        if m.monitor_only {
                            "Monitor only"
                        } else {
                            "Force close…"
                        }
                    };
                    if enabled {
                        self.btn(
                            c,
                            r,
                            name,
                            if i == 0 { PURPLE } else { 0xffa6a0 },
                            if i == 0 { BTN } else { 0x402433 },
                            if i == 0 {
                                Action::Locate(e.path.clone())
                            } else {
                                Action::Close(e.clone(), true)
                            },
                        )
                    } else {
                        c.rect(r, BTN, BTN, 8);
                        c.center(r, name, 14, 0x706782, 1)
                    }
                }
            } else {
                c.text(R(x, y + 20, sz, 60), "Select a running process", 15, DIM, 0)
            }
        }
    }
    fn search(&mut self, c: &mut Canvas, r: R) {
        c.rect(r, BG, LINE, 4);
        c.text(R(r.0 + 9, r.1, 56, r.3), "Search", 13, DIM, 0);
        self.edit = R(r.0 + 65, r.1 + (r.3 - 22) / 2, r.2 - 75, 22);
        self.hits.push((r, Action::Search))
    }

    fn history(&mut self, c: &mut Canvas, m: &mut Model, w: i32, h: i32) {
        let perf = m.page == 3;
        let k = if perf { m.metric } else { 0 };
        let color = if perf { INKS[k] } else { ORANGE };
        let y = if perf { 148 } else { 76 };
        let width = w - 222;
        let ht = (h - y - 8) * 3 / 5 - 12;
        if perf {
            for (i, title) in METRICS.iter().enumerate() {
                let val = [
                    m.frame.cpu,
                    m.frame.memory,
                    m.frame.gpu,
                    m.frame.disk,
                    m.frame.down,
                ][i];
                self.btn(
                    c,
                    R(200 + width * i as i32 / 5, 77, width / 5 - 5, 57),
                    &format!(
                        "{}   {}",
                        title,
                        if i == 4 {
                            num(val, " Mbps", 1)
                        } else {
                            pct(val)
                        }
                    ),
                    INKS[i],
                    if i == k { SELECTED } else { PANEL },
                    Action::Metric(i),
                )
            }
        }
        c.card(R(
            200,
            y,
            width,
            if perf && m.detailed { h - y - 20 } else { ht },
        ));
        c.text(
            R(217, y + 17, width - 400, 44),
            &format!("{} history", METRICS[k]),
            22,
            FG,
            1,
        );
        if perf && m.detailed {
            c.text(R(w - 360, y + 20, 315, 38), "Last 60 samples", 16, FG, 0);
        } else {
            for (i, s) in ["1 min", "5 min", "1 hour", "Live"].iter().enumerate() {
                self.btn(
                    c,
                    R(w - 377 + i as i32 * 84, y + 20, 78, 38),
                    s,
                    if i == 3 && m.chosen.is_none() {
                        MINT
                    } else {
                        FG
                    },
                    if [60, 300, 3600, 0][i] == m.range {
                        SELECTED
                    } else {
                        BTN
                    },
                    Action::Range([60, 300, 3600, 0][i]),
                )
            }
        }
        if perf {
            self.btn(
                c,
                R(w - 528, y + 20, 139, 38),
                if m.detailed {
                    "Overall"
                } else {
                    ["Logical CPUs", "Breakdown", "VRAM", "Disks", "Up / down"][k]
                },
                color,
                BTN,
                Action::DeviceView,
            );
            if m.detailed {
                let full = R(217, y + 70, width - 34, h - y - 112);
                if k == 4 {
                    self.btn(
                        c,
                        R(w - 228, y + 20, 183, 38),
                        "Network by app  →",
                        MINT,
                        BTN,
                        Action::Page(10),
                    );
                }
                devices::draw(self, c, m, full);
                return;
            }
        }
        let points = m.visible();
        let chart = R(265, y + 61, width - 82, ht - 108);
        let max = if k == 4 {
            points.iter().map(|p| p.values[k]).fold(1., f64::max)
        } else {
            100.
        };
        for i in 0..3 {
            c.text(
                R(217, chart.1 + (chart.3 - 22) * i / 2, 48, 22),
                &num(max * (1. - i as f64 / 2.), if k == 4 { "" } else { "%" }, 0),
                12,
                DIM,
                0,
            )
        }
        let by = y + ht + 12;
        c.card(R(200, by, width, h - 20 - by));
        if points.is_empty() {
            c.text(
                R(217, by + 17, width - 34, 32),
                "Collecting CPU samples…",
                19,
                color,
                1,
            );
            return;
        }
        let idx = points
            .iter()
            .position(|p| Some(p.at) == m.chosen)
            .unwrap_or(points.len() - 1);
        let p = points[idx];
        c.plot(
            chart,
            &points
                .iter()
                .map(|p| p.values[k] * 100. / max)
                .collect::<Vec<_>>(),
            points.len(),
            color,
            true,
            Some(idx),
        );
        self.hits.push((chart, Action::Pick(points.len())));
        let trend = dashboard::comparison(&points, k);
        c.text(
            R(218, y + ht - 47, width - 36, 32),
            &format!(
                "{} – {}    ·    {}    ·    Click to inspect",
                points[0].time,
                points.last().unwrap().time,
                trend
            ),
            13,
            DIM,
            0,
        );
        if perf {
            let f = &m.frame;
            let mut info = match k {
                0 => format!(
                    "{} logical processors    ·    {} processes    ·    {} threads    ·    {} handles",
                    cores(),
                    f.rows.len(),
                    f.rows.iter().map(|r| r.threads as u64).sum::<u64>(),
                    f.rows.iter().map(|r| r.handles as u64).sum::<u64>()
                ),
                1 => format!(
                    "{} installed    ·    {} available",
                    mb(f.total),
                    mb((f.total as f64 * (1. - f.memory / 100.)) as u64)
                ),
                2 => format!("Busiest engine    ·    {}",m.telemetry.as_deref().unwrap_or("Checking GPU sensors…")),
                3 => "Average disk active time across physical disks    ·    See Apps for process I/O".into(),
                _ => format!(
                    "↓ {}    ↑ {}    ·    Active network interfaces    ·    Chart shows download speed",
                    num(f.down, " Mbps", 2),
                    num(f.up, " Mbps", 2)
                ),
            };
            if k == 4 {
                self.btn(
                    c,
                    R(w - 228, by + 14, 183, 36),
                    "Network by app  →",
                    MINT,
                    BTN,
                    Action::Page(10),
                );
                if let Some(snapshot) = &m.links {
                    let mut active: Vec<_> = m
                        .frame
                        .rows
                        .iter()
                        .filter_map(|r| {
                            let n = snapshot.links.get(&r.id)?.tcp;
                            (n > 0).then_some((n, friendly(&r.name)))
                        })
                        .collect();
                    active.sort_unstable_by_key(|a| std::cmp::Reverse(a.0));
                    let names = active
                        .into_iter()
                        .take(4)
                        .map(|(n, name)| format!("{name} ({n})"))
                        .collect::<Vec<_>>()
                        .join("    ");
                    if !names.is_empty() {
                        info.push_str(&format!("\nTCP connections    {names}"));
                    }
                }
            }
            if k <= 2 {
                info.push('\n');
                info.push_str(&system::hardware(k));
            }
            c.text(
                R(217, by + 17, width - 34, 34),
                &format!(
                    "{}    ·    {}    {}",
                    p.time,
                    METRICS[k],
                    num(p.values[k], if k == 4 { " Mbps" } else { "%" }, 1)
                ),
                19,
                color,
                1,
            );
            c.text(R(217, by + 54, width - 34, 30), "Live details", 16, FG, 1);
            c.label(
                R(217, by + 86, width - 34, 84),
                &info,
                15,
                DIM,
                0,
                DT_WORDBREAK,
            );
            return;
        }
        c.text(
            R(217, by + 17, width - 34, 32),
            &format!(
                "{}    ·    {} CPU     /     {} memory     /     {} GPU     /     {} disk",
                p.time,
                pct(p.values[0]),
                pct(p.values[1]),
                pct(p.values[2]),
                pct(p.values[3])
            ),
            19,
            color,
            1,
        );
        c.text(
            R(217, by + 49, width - 34, 30),
            &p.top
                .first()
                .map(|r| {
                    format!(
                        "{} used the most measured CPU at this point.",
                        friendly(&r.app.name)
                    )
                })
                .unwrap_or("No measurable process activity.".into()),
            14,
            DIM,
            0,
        );
        let top = p.top.clone();
        let area = R(217, by + 79, width - 34, h - by - 116);
        self.bar(c, m, area, 2, top.len() as i32 * 38);
        let clip = c.clip(area);
        for (i, e) in top.iter().enumerate() {
            let yy = area.1 + i as i32 * 38 - m.y[2] as i32;
            c.app_icon(R(224, yy + 7, 24, 24), &e.app);
            c.text(R(255, yy, 210, 38), friendly(&e.app.name), 14, FG, 0);
            c.rect(
                R(
                    465,
                    yy + 14,
                    ((area.2 - 350) as f64 * e.cpu / 100.) as i32,
                    9,
                ),
                color,
                color,
                4,
            );
            c.text(R(w - 126, yy, 76, 38), &num(e.cpu, "%", 1), 15, color, 1)
        }
        c.restore(clip);
    }
    fn settings(&mut self, c: &mut Canvas, m: &Model, w: i32, h: i32) {
        c.card(R(200, 76, w - 222, h - 96));
        let width = w - 270;
        if m.integration {
            self.windows_integration(c, width);
            return;
        }
        c.text(R(224, 88, width, 34), "Refresh interval", 17, FG, 1);
        for (i, n) in ["Fast   0.5 s", "Normal   1 s", "Slow   2 s", "Low   5 s"]
            .iter()
            .enumerate()
        {
            self.btn(
                c,
                R(224 + i as i32 * width / 4, 130, width / 4 - 8, 36),
                n,
                if m.rate == i { CYAN } else { FG },
                if m.rate == i { SELECTED } else { BTN },
                Action::Rate(i),
            )
        }
        c.text(R(224, 178, width, 36), "Opening view", 17, FG, 1);
        for (i, n) in TITLES.iter().enumerate() {
            self.btn(
                c,
                R(
                    224 + (i % 6) as i32 * width / 6,
                    220 + (i / 6) as i32 * 42,
                    width / 6 - 8,
                    36,
                ),
                n,
                if m.default_page == i { CYAN } else { FG },
                if m.default_page == i { SELECTED } else { BTN },
                Action::DefaultPage(i),
            )
        }
        c.fill(R(224, 315, width, 1), LINE);
        self.checkbox(c, R(224, 326, 177, 38), "Always on top", m.top, Action::Top);
        self.checkbox(
            c,
            R(414, 326, 275, 38),
            "Show app speeds at launch",
            m.auto_net,
            Action::AutoNet,
        );
        self.btn(
            c,
            R(width, 326, 216, 38),
            "Windows Task Manager",
            FG,
            BTN,
            Action::Open("Taskmgr.exe"),
        );
        c.fill(R(224, 375, width, 1), LINE);
        c.text(R(224, 383, width, 32), "Software updates", 17, FG, 1);
        self.checkbox(
            c,
            R(224, 419, 224, 38),
            "Check automatically",
            m.auto_updates,
            Action::AutoUpdates,
        );
        self.btn(
            c,
            R(458, 419, 178, 38),
            match &m.update {
                updates::Status::Available(_) => "Install update…",
                updates::Status::Checking => "Checking…",
                updates::Status::Downloading => "Verifying…",
                _ => "Check for updates",
            },
            CYAN,
            BTN,
            Action::Update,
        );
        c.label(
            R(650, 425, width - 426, 42),
            &m.update.text(),
            14,
            DIM,
            0,
            DT_WORDBREAK,
        );
        c.label(R(224,470,width,56),"Pulse checks GitHub for signed updates at launch and once a day. You choose when to install. Save app totals in App history before restarting.",14,DIM,0,DT_WORDBREAK);
        c.fill(R(224, 515, width, 1), LINE);
        self.checkbox(
            c,
            R(224, 522, 162, 36),
            "Monitor only",
            m.monitor_only,
            Action::MonitorOnly,
        );
        c.label(
            R(395, 525, width - 171, 43),
            "Block process, service, startup and user changes, new tasks and memory dumps.",
            13,
            DIM,
            0,
            DT_WORDBREAK,
        );
        self.btn(
            c,
            R(224, 562, 225, 34),
            "Windows Integration…",
            CYAN,
            BTN,
            Action::Integration,
        );
        c.text(
            R(466, 562, width - 242, 34),
            "Ctrl+Shift+Esc, desktop menu and restore options",
            13,
            DIM,
            0,
        );
        if h >= 650 {
            c.text(
                R(224, 604, width, 23),
                "Ctrl+F   Search        Ctrl+1 to Ctrl+9   Switch views",
                13,
                DIM,
                0,
            );
        }
    }
    fn windows_integration(&mut self, c: &mut Canvas, width: i32) {
        let right = 224 + width;
        c.text(
            R(224, 94, width - 186, 36),
            "Windows Integration",
            21,
            FG,
            1,
        );
        self.btn(
            c,
            R(right - 164, 94, 164, 34),
            "Back to Settings",
            FG,
            BTN,
            Action::Page(9),
        );
        c.text(
            R(224, 138, width, 28),
            "Only your Windows account is affected. Windows Task Manager stays installed.",
            14,
            DIM,
            0,
        );
        c.fill(R(224, 183, width, 1), LINE);
        c.text(R(224, 195, width, 30), "Ctrl+Shift+Esc", 17, FG, 1);
        let status = shortcut::status();
        let (msg, color) = match status {
            Ok((true, true)) => ("Pulse helper running", MINT),
            Ok((false, false)) => ("Windows shortcut", DIM),
            Ok((true, false)) => ("Helper stopped. Select Pulse to restart.", ORANGE),
            Ok((false, true)) => ("Helper still running. Select Windows to stop.", ORANGE),
            Err(_) => ("Check for another Pulse installation.", ORANGE),
        };
        c.text(R(224, 235, width - 366, 38), msg, 14, color, 0);
        for (i, name) in ["Windows", "Pulse"].iter().enumerate() {
            let on = i == 1;
            let selected = status == Ok((on, on));
            self.btn(
                c,
                R(right - 350 + 180 * i as i32, 235, 170, 38),
                name,
                if selected { CYAN } else { FG },
                if selected { SELECTED } else { BTN },
                Action::Shortcut(on),
            );
        }
        c.label(R(224,283,width,45),"Choosing Pulse starts a helper at sign-in. It works when Pulse is closed and never saves or sends keystrokes.",14,DIM,0,DT_WORDBREAK);
        c.fill(R(224, 334, width, 1), LINE);
        c.text(
            R(224, 347, width, 30),
            "Desktop right-click menu",
            17,
            FG,
            1,
        );
        match integration::desktop() {
            Ok(on) => self.checkbox(
                c,
                R(224, 383, width, 36),
                "Show Pulse Task Manager on the desktop menu",
                on,
                Action::DesktopMenu(!on),
            ),
            Err(_) => c.text(
                R(224, 383, width, 36),
                "Menu unavailable. Check for an existing entry from another installation.",
                14,
                ORANGE,
                0,
            ),
        }
        c.text(
            R(224, 420, width, 30),
            "Right-click empty desktop space. On Windows 11, choose Show more options.",
            14,
            DIM,
            0,
        );
        c.fill(R(224, 465, width, 1), LINE);
        c.text(
            R(224, 478, width, 30),
            "The taskbar menu and Ctrl+Alt+Delete still open Windows Task Manager.",
            14,
            DIM,
            0,
        );
        self.btn(
            c,
            R(224, 520, 250, 38),
            "Open Windows Task Manager",
            FG,
            BTN,
            Action::Open("Taskmgr.exe"),
        );
        self.btn(
            c,
            R(right - 236, 520, 236, 38),
            "Restore Windows defaults",
            FG,
            BTN,
            Action::RestoreWindows,
        );
        c.text(R(224,565,width,26),"Restore stops the helper and removes both Pulse integrations. Other settings stay as they are.",13,DIM,0);
    }
    fn checkbox(&mut self, c: &mut Canvas, r: R, label: &str, checked: bool, action: Action) {
        let box_rect = R(r.0 + 5, r.1 + (r.3 - 18) / 2, 18, 18);
        let fill = if checked { CYAN } else { BG };
        c.rect(
            box_rect,
            fill,
            if self.hot(r) || checked { CYAN } else { DIM },
            3,
        );
        if checked {
            c.center(box_rect, "\u{e73e}", 13, BG, 2);
        }
        c.text(R(r.0 + 33, r.1, r.2 - 33, r.3), label, 14, FG, 0);
        self.hits.push((r, action));
    }
    fn more(&mut self, c: &mut Canvas, m: &mut Model, w: i32, h: i32) {
        let width = w - 222;
        let page = m.page;
        let (headers, mut rows, note): (Vec<&str>, Vec<Vec<String>>, String) = match page {
10=>(
 vec!["App","PID","TCP","Local","UDP","↓ Mbps","↑ Mbps","Mbps","MiB"],
 m.frame.rows.iter().filter_map(|r|{
 let link=m.links.as_ref().and_then(|v|v.links.get(&r.id)).copied().unwrap_or_default();
 let rate=m.speeds.get(&key(r)).copied().unwrap_or_default();
 let transferred=m.insights.tracks.get(&key(r)).and_then(|t|t.transfer).map(|[a,b]|a.saturating_add(b));
 if link.tcp+link.local+link.udp==0 && rate==[0.,0.] && transferred.unwrap_or(0)==0{return None}
 let value=|v| if m.net_ready{num(v,"",3)}else{"—".into()};
 Some(vec![friendly(&r.name).into(),r.id.to_string(),link.tcp.to_string(),link.local.to_string(),link.udp.to_string(),value(rate[0]),value(rate[1]),value(rate[0]+rate[1]),transferred.map_or_else(||"—".into(),|v|num(v as f64/1048576.,"",2))])
 }).collect(),
 match &m.links{
 None=>"Waiting for a network sample…",
 Some(v) if v.partial=>"Windows returned partial connection data. Some apps may be missing.",
 _ if m.net_pending=>"Starting app speeds…",
 _ if m.network.is_some()=>"MiB includes local traffic since tracking began. Select a process for TCP peers and transfer totals.",
 _=>"TCP connections and UDP ports can be idle. Enable speeds to measure actual traffic."
 }.into()
 ),
            4 => (
                vec![
                    "Application",
                    "CPU time (s)",
                    "I/O (MiB)",
                    "Peak RAM","Net (MiB)",
                    "Last seen",
                ],
                m.saved.as_ref().unwrap_or(&m.totals)
                    .values()
                    .map(|u| {
                        vec![
                            friendly(&u.name).into(),
                            num(u.cpu, "", 2),
                            num(u.io, "", 1),
                            mb(u.peak),u.bytes.map_or("—".into(),|b|num(b as f64/1048576.,"",2)),
                            u.last.clone(),
                        ]
                    })
                    .collect(),
                if m.saved.is_some(){"Saved sessions from the last 30 days · Grouped by app name · Network totals cover tracked intervals.".into()}else{"Since launch or reset · Estimated CPU and I/O · Network totals cover tracked intervals only.".into()},
            ),
            5 => (
                vec!["Name", "Scope", "Status", "Impact", "Command"],
                m.extra.iter().map(|r|{let mut v=r.clone();v.insert(3,if v[2]=="Disabled"{"None".into()}else{startup::rating(&v[3],m.boot.as_ref(),&m.launch_cost)});v}).collect(),
                "Select an entry to change it · log = sign-in CPU and disk · est. = observed launch estimate.".into(),
            ),
            6 => (
                vec!["User", "Session", "Status", "Processes", "CPU", "Memory"],
                m.extra
                    .iter()
                    .map(|v| {
                        let id = v[1].parse().unwrap_or(u32::MAX);
                        let mut row = v.clone();
                        let mut n = 0;
                        let mut cpu = 0.;
                        let mut ram = 0;
                        for e in m.frame.rows.iter().filter(|e| e.session == id) {
                            n += 1;
                            cpu += e.cpu.max(0.);
                            ram += e.ram
                        }
                        row.extend([n.to_string(), num(cpu, "%", 1), mb(ram)]);
                        row
                    })
                    .collect(),
                "Select a user to inspect processes. Right-click for session controls.".into(),
            ),
            7 => (
                vec![
                    "Process", "PID", "CPU", "Memory", "Threads", "Handles", "Priority", "Parent",
                    "Session",
                ],
                m.frame
                    .rows
                    .iter()
                    .filter(|r| m.session.is_none_or(|s| s == r.session))
                    .map(|e| {
                        vec![
                            e.name.clone(),
                            e.id.to_string(),
                            num(e.cpu, "%", 1),
                            mb(e.ram),
                            e.threads.to_string(),
                            e.handles.to_string(),
                            e.priority.to_string(),
                            e.parent.to_string(),
                            e.session.to_string(),
                        ]
                    })
                    .collect(),
                if let Some(s) = m.session {
                    format!("Session {s} · Select Details again for all processes.")
                } else {
                    "Select a process to inspect its file and connections. Right-click for actions.".into()
                },
            ),
            _ => (
                vec!["Service", "Display name", "Status", "PID"],
                m.extra.clone(),
                "Select a service to start, stop, restart or locate its process.".into(),
            ),
        };
        let note = if let Some(pid) = m.pid_filter {
            let column = if page == 8 { 3 } else { 1 };
            rows.retain(|r| r[column].parse::<u32>() == Ok(pid));
            format!(
                "PID {pid}   ·   Select {} again to show all entries.",
                TITLES[page]
            )
        } else {
            note
        };
        c.card(R(200, 76, width, h - 96));
        let x = 217;
        let ww = width - 34;
        self.search(
            c,
            R(
                x,
                93,
                ww - if page == 4 {
                    545
                } else if page == 10 {
                    407
                } else {
                    215
                },
                43,
            ),
        );
        if page == 4 {
            self.btn(
                c,
                R(w - 562, 95, 123, 39),
                if m.saved.is_none() {
                    "Save session"
                } else {
                    "Live session"
                },
                CYAN,
                BTN,
                if m.saved.is_none() {
                    Action::SaveSession
                } else {
                    Action::Saved
                },
            );
        }
        if matches!(page, 4 | 10) {
            self.btn(
                c,
                R(w - 430, 95, 184, 39),
                if m.net_pending {
                    "Starting…"
                } else if m.network.is_some() {
                    "Stop network counts"
                } else {
                    "Enable speeds"
                },
                MINT,
                BTN,
                Action::Network,
            );
        }
        let (s, a) = match page {
            10 => ("Performance graph", Action::Metric(4)),
            4 if m.saved.is_some() => ("Windows data usage", Action::Open("ms-settings:datausage")),
            4 => ("Reset history", Action::Reset),
            5 => (
                "Manage startup apps",
                Action::Open("ms-settings:startupapps"),
            ),
            8 => ("Open Services", Action::Open("services.msc")),
            _ => ("Refresh", Action::Refresh),
        };
        self.btn(c, R(w - 237, 95, 198, 39), s, CYAN, BTN, a);
        c.text(R(x, 144, ww, 28), &note, 14, DIM, 0);
        let q = m.query.trim().to_lowercase();
        if !q.is_empty() {
            rows.retain(|r| r.iter().any(|s| s.to_lowercase().contains(&q)))
        }
        let idx = m.list_sort.min(headers.len() - 1);
        rows.sort_by(|a, b| {
            let val = |s: &String| {
                s.trim_end_matches(" MB")
                    .trim_end_matches('%')
                    .parse::<f64>()
                    .ok()
            };
            let o = if matches!(idx, 0) || page == 5 || page == 8 && idx != 3 {
                a[idx].to_lowercase().cmp(&b[idx].to_lowercase())
            } else if idx == headers.len() - 1 && page == 4 || page == 6 && idx == 2 {
                a[idx].cmp(&b[idx])
            } else {
                val(&a[idx])
                    .partial_cmp(&val(&b[idx]))
                    .unwrap_or(std::cmp::Ordering::Equal)
            };
            if m.descending { o.reverse() } else { o }
        });
        let offsets: &[i32] = match page {
            10 => &[0, 21, 30, 37, 45, 52, 64, 76, 88, 100],
            4 => &[0, 27, 42, 55, 70, 85, 100],
            5 => &[0, 22, 38, 51, 68, 100],
            6 => &[0, 23, 35, 52, 69, 82, 100],
            7 => &[0, 21, 30, 39, 51, 61, 71, 81, 90, 100],
            _ => &[0, 26, 71, 88, 100],
        };
        let cx = |i: usize| x + (ww - 12) * offsets[i] / 100;
        for (i, n) in headers.iter().enumerate() {
            let arrow = if i != idx {
                ""
            } else if m.descending {
                " ↓"
            } else {
                " ↑"
            };
            self.btn(
                c,
                R(cx(i), 177, cx(i + 1) - cx(i) - 2, 36),
                &format!("{n}{arrow}"),
                if i == idx { CYAN } else { DIM },
                PANEL,
                Action::Sort(i),
            )
        }
        let area = R(x, 219, ww, h - 256);
        self.bar(c, m, area, 0, rows.len() as i32 * 42);
        let clip = c.clip(area);
        if rows.is_empty() {
            c.text(
                R(x, 220, ww, 50),
                "No matching entries available",
                15,
                DIM,
                0,
            )
        }
        for (i, row) in rows
            .iter()
            .enumerate()
            .skip(m.y[0] / 42)
            .take(area.3 as usize / 42 + 2)
        {
            let y = 219 + i as i32 * 42 - m.y[0] as i32;
            let r = R(x, y, ww - 12, 42);
            if self.hot(r) {
                c.rect(r, BTN, BTN, 6)
            }
            for (j, s) in row.iter().take(headers.len()).enumerate() {
                let color = if s == "Running" || s == "Enabled" || s == "Active" {
                    MINT
                } else if j == 0 {
                    FG
                } else {
                    DIM
                };
                c.center(
                    R(cx(j) + 3, y, cx(j + 1) - cx(j) - 6, 42),
                    s,
                    14,
                    color,
                    (j == 0) as u8,
                )
            }
            let mut hit = r;
            hit.1 = y.max(219);
            hit.3 = (y + 42).min(h - 37) - hit.1;
            let a = match page {
                5 => Some(Action::Startup(row.clone())),
                6 => Some(Action::Session(row[1].parse().unwrap_or_default())),
                7 | 10 => m
                    .frame
                    .rows
                    .iter()
                    .find(|r| r.id.to_string() == row[1])
                    .map(|r| Action::Inspect(key(r))),
                8 if matches!(row[2].as_str(), "Running" | "Stopped") => Some(Action::Service(
                    row[0].clone(),
                    row[2] == "Stopped",
                    row[3].parse().ok(),
                )),
                _ => Some(Action::Info(row.join("\n"))),
            };
            if let Some(act) = a {
                self.hits.push((hit, act))
            }
        }
        c.restore(clip);
    }
}

fn speed(v: f64) -> String {
    if v == 0. {
        "0 Mbps".into()
    } else if v < 0.001 {
        "<0.001 Mbps".into()
    } else if v < 1. {
        format!("{v:.3} Mbps")
    } else if v < 100. {
        format!("{v:.2} Mbps")
    } else {
        format!("{v:.0} Mbps")
    }
}
#[test]
fn speed_labels() {
    assert_eq!(speed(0.), "0 Mbps");
    assert_eq!(speed(0.00001), "<0.001 Mbps");
    assert_eq!(speed(1.25), "1.25 Mbps");
}

fn live_label(ms: u64) -> &'static str {
    match ms {
        500 => "●   Live   ·   0.5 s",
        1000 => "●   Live   ·   1 s",
        2000 => "●   Live   ·   2 s",
        5000 => "●   Live   ·   5 s",
        _ => "●   Live monitoring",
    }
}
#[test]
fn refresh_indicator_follows_settings() {
    for ms in RATES {
        assert!(live_label(ms).ends_with(&format!("{} s", ms as f64 / 1000.)));
    }
}

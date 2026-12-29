use super::*;
pub const TOP: usize = 20;
pub const HEADERS: [&str; 6] = ["App", "CPU", "Memory", "I/O MB/s", "GPU", "Network"];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub grouped: bool,
    pub heat: bool,
    pub widths: [i32; 6],
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            grouped: true,
            heat: true,
            widths: [30, 12, 15, 12, 11, 20],
        }
    }
}
impl Layout {
    pub fn save(self) {
        if let Some(path) = settings_path() {
            let _ = std::fs::create_dir_all(path.parent().unwrap());
            let data = format!(
                "{} {} {}",
                self.grouped as u8,
                self.heat as u8,
                self.widths.map(|x| x.to_string()).join(" ")
            );
            let _ = std::fs::write(path.with_file_name("columns.txt"), data);
        }
    }
    pub fn load() -> Self {
        settings_path()
            .and_then(|p| std::fs::read_to_string(p.with_file_name("columns.txt")).ok())
            .and_then(|s| Self::parse(&s))
            .unwrap_or_default()
    }
    fn parse(s: &str) -> Option<Self> {
        let v = s
            .split_whitespace()
            .map(str::parse::<i32>)
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        let widths: [i32; 6] = v.get(2..)?.try_into().ok()?;
        (widths[0] > 0
            && widths.iter().all(|n| (0..=10000).contains(n))
            && widths[1..].iter().any(|n| *n > 0))
        .then(|| Self {
            grouped: v[0] != 0,
            heat: v[1] != 0,
            widths,
        })
    }
    pub fn edges(self, width: i32) -> [i32; 7] {
        let min = [122, 51, 76, 56, 51, 95];
        let mut left = width;
        let mut weight = self.widths.iter().sum::<i32>();
        let mut edges = [213; 7];
        for i in 0..6 {
            if self.widths[i] > 0 {
                left -= min[i]
            }
        }
        for i in 0..6 {
            let w = self.widths[i];
            let extra = (left as i64 * w as i64 / weight.max(1) as i64) as i32;
            edges[i + 1] = edges[i] + if w == 0 { 0 } else { min[i] + extra };
            weight -= w;
            left -= extra;
        }
        edges
    }
    pub fn resize(&mut self, i: usize, j: usize, delta: i32, width: i32) {
        let min = [122, 51, 76, 56, 51, 95];
        let e = self.edges(width);
        let mut sizes: [i32; 6] = std::array::from_fn(|k| {
            if self.widths[k] == 0 {
                0
            } else {
                (e[k + 1] - e[k] - min[k]).max(1)
            }
        });
        let d = delta.clamp(1 - sizes[i], sizes[j] - 1);
        sizes[i] += d;
        sizes[j] -= d;
        self.widths = sizes;
    }
}
pub struct Line<'a> {
    pub row: &'a Row,
    pub depth: usize,
    pub n: usize,
    pub values: [f64; 5],
}
impl<'a> Line<'a> {
    fn new(m: &Model, row: &'a Row) -> Self {
        Self {
            row,
            depth: 0,
            n: 0,
            values: [
                row.cpu,
                row.ram as f64,
                row.io,
                row.gpu,
                if m.net_ready {
                    m.net_mbps(row)
                } else {
                    f64::NAN
                },
            ],
        }
    }
}
pub fn lines(m: &Model) -> Vec<Line<'_>> {
    let overview = m.page == 0;
    let grouped = m.layout.grouped && (overview || !m.tree) && m.query.trim().is_empty();
    let all = if grouped && m.sort > 0 && m.session.is_none() {
        m.frame.rows.iter().collect()
    } else {
        m.matching()
    };
    let limit = if overview { TOP } else { usize::MAX };
    if m.tree && !overview && m.query.trim().is_empty() {
        return tree::order(all, &m.expanded)
            .into_iter()
            .map(|item| Line {
                depth: item.depth,
                n: item.children,
                ..Line::new(m, item.row)
            })
            .collect();
    }
    if !m.layout.grouped || !m.query.trim().is_empty() {
        return all
            .into_iter()
            .take(limit)
            .map(|r| Line::new(m, r))
            .collect();
    }
    // Only join a verified parent in this session running the same executable.
    let ids: HashMap<_, _> = all.iter().map(|r| (r.id, *r)).collect();
    let mut children: HashMap<Key, Vec<&Row>> = HashMap::new();
    let mut roots = Vec::new();
    for r in all {
        let mut root = r;
        while let Some(p) = ids.get(&root.parent) {
            if p.path.is_empty()
                || !p.path.eq_ignore_ascii_case(&root.path)
                || p.session != root.session
                || p.born == 0
                || (p.born, p.id) >= (root.born, root.id)
            {
                break;
            }
            root = p;
        }
        if root.id == r.id {
            roots.push(Line::new(m, r))
        } else {
            children.entry(key(root)).or_default().push(r)
        }
    }
    for l in &mut roots {
        if let Some(kids) = children.get(&key(l.row)) {
            l.n = kids.len() + 1;
            for r in kids {
                for (i, v) in Line::new(m, r).values.into_iter().enumerate() {
                    let t = &mut l.values[i];
                    if !t.is_finite() || i == 3 {
                        *t = t.max(v)
                    } else if v.is_finite() {
                        *t += v
                    }
                }
            }
        }
    }
    if m.sort > 0 {
        let k = m.sort - 1;
        roots.sort_by(|a, b| {
            let cmp = b.values[k].max(-1.).total_cmp(&a.values[k].max(-1.));
            if m.reverse { cmp.reverse() } else { cmp }
        });
    }
    let mut out = Vec::new();
    for line in roots.into_iter().take(limit) {
        let r = line.row;
        let open = line.n > 0 && m.expanded.contains(&key(r));
        out.push(line);
        if open {
            for child in std::iter::once(r).chain(children[&key(r)].iter().copied()) {
                out.push(Line {
                    depth: 1,
                    ..Line::new(m, child)
                })
            }
        }
    }
    out
}
pub fn intensity(i: usize, value: f64, total: u64) -> f64 {
    let limit = [50., total as f64 * 0.25, 50., 80., 100.][i];
    if !value.is_finite() || limit <= 0. {
        return 0.;
    }
    (value / limit).clamp(0., 1.)
}
pub fn insight(m: &Model, r: &Row) -> String {
    let v = Line::new(m, r).values;
    let Some((i, level)) = v
        .iter()
        .enumerate()
        .map(|(i, x)| (i, intensity(i, *x, m.frame.total)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return String::new();
    };
    if level < 0.4 {
        return "No high readings in this sample. Use History to check for earlier spikes.".into();
    }
    match i {
        0 => format!(
            "Using {} of CPU capacity. If the PC feels slow, check History to see how long it lasts.",
            pct(r.cpu)
        ),
        1 => format!(
            "Using {} of installed RAM. Check free memory before closing other apps.",
            pct(v[1] * 100. / m.frame.total as f64)
        ),
        2 => format!(
            "Moving {:.1} MB/s. File copies or updates can raise I/O. This includes more than disk traffic.",
            v[2]
        ),
        3 => format!(
            "GPU usage is {}. Games, video and rendering can cause this.",
            pct(v[3])
        ),
        _ => format!(
            "Transferring {:.1} Mbps. Check Network to separate uploads and downloads.",
            v[4]
        ),
    }
}

pub fn comparison(points: &[&Sample], k: usize) -> String {
    let mut halves = [(0., 0usize); 2];
    let mut peak = f64::NEG_INFINITY;
    let mut when = "";
    let Some((first, last)) = points.first().zip(points.last()) else {
        return "Waiting for samples".into();
    };
    let midpoint = first.at + (last.at - first.at) / 2;
    for p in points {
        let v = p.values[k];
        if !v.is_finite() {
            continue;
        }
        let part = &mut halves[usize::from(p.at > midpoint)];
        part.0 += v;
        part.1 += 1;
        if v > peak {
            peak = v;
            when = &p.time;
        }
    }
    let [(a, n), (b, m)] = halves;
    if m == 0 || n == 0 {
        return "Collecting comparison samples…".into();
    }
    let unit = if k == 4 { " Mbps" } else { "%" };
    format!(
        "First half avg {}    Second half {}    Peak {} at {}",
        num(a / n as f64, unit, 1),
        num(b / m as f64, unit, 1),
        num(peak, unit, 1),
        when
    )
}
#[cfg(test)]
mod checks {
    use super::*;
    #[test]
    fn families() {
        let mut m = Model::default();
        for id in 1..=25 {
            m.frame.rows.push(Row {
                id,
                born: id as u64,
                parent: if id <= 3 { id - 1 } else { 0 },
                path: "app.exe".into(),
                cpu: if id == 4 { 5. } else { 2. },
                ram: 4,
                gpu: 33.,
                ..Default::default()
            });
        }
        m.net_ready = true;
        m.speeds.insert((2, 2), [3., 5.]);
        let lines = lines(&m);
        assert_eq!(lines.len(), 20);
        assert_eq!(lines[0].n, 3);
        assert_eq!(lines[0].values, [6., 12., 0., 33., 8.]);
        m.expanded.insert((1, 1));
        assert_eq!(super::lines(&m).len(), 23);
        m.frame.rows[1].session = 5;
        assert!(super::lines(&m).iter().all(|r| r.n == 0));
        m.page = 1;
        assert_eq!(super::lines(&m).len(), 25);
        m.frame.rows[1].session = 0;
        m.frame.rows[0].born = 99;
        assert!(!super::lines(&m).iter().any(|l| l.n == 3));
    }
    #[test]
    fn column_bounds() {
        let mut l = Layout::default();
        l.widths[3] = 0;
        for d in [-500, 50, 500] {
            l.resize(2, 4, d, 510);
            let e = l.edges(510);
            assert_eq!(e[3], e[4]);
            assert_eq!(e[6], 723);
            assert!(e[5] - e[4] >= 51);
        }
        assert!(Layout::parse("1 1 2 0 0 0 0 0").is_none());
        assert_eq!(
            Layout::parse("1 1 30 12 15 12 11 20"),
            Some(Layout::default())
        );
    }
    #[test]
    fn trends() {
        let mut m = Model::default();
        for n in 0..4 {
            m.accept(
                Frame {
                    cpu: 10. * n as f64,
                    ..Default::default()
                },
                n * 1000,
                format!("t{n}"),
                4,
            );
        }
        let text = comparison(&m.visible(), 0);
        assert!(
            text.contains("First half avg 5.0%")
                && text.contains("Second half 25.0%")
                && text.contains("30.0% at t3")
        );
        assert_eq!(intensity(0, f64::NAN, 1), 0.);
        assert!(
            insight(
                &m,
                &Row {
                    cpu: 80.,
                    ..Default::default()
                }
            )
            .contains("CPU")
        );
    }
}

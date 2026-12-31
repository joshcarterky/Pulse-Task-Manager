use super::*;
use std::collections::VecDeque;
pub const TITLES: [&str; 12] = [
    "Overview",
    "Apps",
    "History",
    "Performance",
    "App history",
    "Startup apps",
    "Users",
    "Details",
    "Services",
    "Settings",
    "Network",
    "Insights",
];
pub const METRICS: [&str; 5] = ["CPU", "Memory", "GPU", "Disk", "Network"];
pub const INKS: [u32; 5] = [CYAN, PURPLE, MINT, ORANGE, MINT];
pub const RATES: [u64; 4] = [500, 1000, 2000, 5000];
pub fn num(n: f64, unit: &str, d: usize) -> String {
    if n.is_finite() {
        format!("{n:.d$}{unit}")
    } else {
        "—".into()
    }
}
pub fn pct(n: f64) -> String {
    num(n, "%", 0)
}
pub fn mb(n: u64) -> String {
    num(n as f64 / 1048576., " MB", 0)
}
pub fn friendly(n: &str) -> &str {
    match n.to_lowercase().as_str() {
        "chrome" => "Google Chrome",
        "msedge" => "Microsoft Edge",
        "explorer" => "Windows Explorer",
        "code" => "Visual Studio Code",
        "msmpeng" => "Microsoft Defender",
        "svchost" => "Service Host",
        "dwm" => "Desktop Window Manager",
        _ => n,
    }
}
pub fn category(e: &Row) -> String {
    match e.name.to_lowercase().as_str() {
        "chrome" | "msedge" | "firefox" => "Web browser",
        "explorer" => "Windows file manager",
        "steam" => "Game library",
        "discord" => "Voice and text chat",
        "spotify" => "Music and podcasts",
        "code" => "Code editor",
        "teams" | "ms-teams" => "Meetings and chat",
        "pulse" | "pulsenative" | "pulse_native" => "System monitor",
        "notepad" => "Text editor",
        "svchost" => "Windows service host",
        _ => return format!("PID {}", e.id),
    }
    .into()
}
pub fn explain(n: &str) -> &'static str {
    match n.to_lowercase().as_str() {
        "chrome" | "firefox" | "msedge" => {
            "Web browser. Closing it can interrupt downloads and unsaved forms."
        }
        "discord" => {
            "Voice and text chat. Closing the window may leave Discord running in the tray."
        }
        "steam" => "Game library and updater. Closing Steam can interrupt downloads.",
        "explorer" => "Runs your desktop, taskbar and file manager. Leave it running.",
        "code" => "Code editor. Save your changes before closing.",
        "svchost" => "Hosts Windows services. Leave this process running.",
        "msmpeng" => "Microsoft Defender scanning service. Leave it running.",
        "dwm" => "Draws your desktop and windows. Leave it running.",
        "pulse" | "pulse_native" | "pulsenative" => {
            "This monitor. Closing it clears the history for this session."
        }
        _ => "No description available. Check the file location before closing an unfamiliar app.",
    }
}
pub fn clock() -> String {
    unsafe {
        let mut t = zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
    }
}
pub type Key = (u32, u64);
pub fn key(e: &Row) -> Key {
    (e.id, e.born)
}
#[derive(Clone, Debug)]
pub enum Action {
    Info(String),
    Page(usize),
    Startup(Vec<String>),
    Network,
    Tree,
    Compact,
    Columns,
    Resize(usize, usize, i32),
    Expand(Key),
    DeviceView,
    Pause,
    Sort(usize),
    Select(Key),
    Inspect(Key),
    Back,
    InsightTab(usize),
    Pick(usize),
    Range(u64),
    Metric(usize),
    Locate(String),
    Close(Row, bool),
    Rate(usize),
    Top,
    Integration,
    Shortcut(bool),
    DesktopMenu(bool),
    RestoreWindows,
    AutoNet,
    Update,
    AutoUpdates,
    MonitorOnly,
    Reset,
    Open(&'static str),
    Service(String, bool, Option<u32>),
    FilterPid(usize, u32),
    Session(u32),
    Search,
    Scroll(usize),
    Refresh,
    NewTask,
    BootLog,
    SaveSession,
    Saved,
    DefaultPage(usize),
}
#[derive(Clone)]
pub struct CpuLeader {
    pub app: std::rc::Rc<Row>,
    pub cpu: f64,
}
pub struct Sample {
    pub time: String,
    pub at: u64,
    pub values: [f64; 5],
    pub top: Vec<CpuLeader>,
}
#[derive(Default)]
pub struct Usage {
    pub bytes: Option<u64>,
    pub cpu: f64,
    pub io: f64,
    pub peak: u64,
    pub name: String,
    pub last: String,
}
pub struct Model {
    pub insights: insights::Tracker,
    pub insight_tab: usize,
    pub inspector: Option<inspector::Inspection>,
    pub integration: bool,
    pub monitor_only: bool,
    pub auto_updates: bool,
    pub update: updates::Status,
    pub boot: Option<HashMap<String, (u64, u64)>>,
    pub launch_cost: HashMap<String, (u64, u64)>,
    pub pid_filter: Option<u32>,
    pub links: Option<network::Snapshot>,
    pub speeds: HashMap<Key, [f64; 2]>,
    pub network: Option<meter::Meter>,
    pub auto_net: bool,
    pub net_ready: bool,
    pub net_pending: bool,
    pub page: usize,
    pub compact: bool,
    pub telemetry: Option<String>,
    pub layout: dashboard::Layout,
    pub tree: bool,
    pub expanded: std::collections::HashSet<Key>,
    pub detailed: bool,
    pub charts: crate::devices::Charts,
    pub paused: bool,
    pub error: bool,
    pub top: bool,
    pub rate: usize,
    pub default_page: usize,
    pub query: String,
    pub sort: usize,
    pub reverse: bool,
    pub selected: Option<Key>,
    pub session: Option<u32>,
    pub y: [usize; 3],
    pub limit: [usize; 3],
    pub frame: Frame,
    pub time: String,
    pub peak: f64,
    pub history: VecDeque<Sample>,
    pub range: u64,
    pub chosen: Option<u64>,
    pub metric: usize,
    pub session_id: u128,
    pub saved: Option<HashMap<String, Usage>>,
    pub totals: HashMap<String, Usage>,
    pub extra: Vec<Vec<String>>,
    pub extra_at: u64,
    pub list_sort: usize,
    pub descending: bool,
    pub last: u64,
}
impl Default for Model {
    fn default() -> Self {
        Self {
            insights: Default::default(),
            insight_tab: 0,
            inspector: None,
            boot: None,
            integration: false,
            monitor_only: false,
            auto_updates: true,
            update: Default::default(),
            launch_cost: Default::default(),
            pid_filter: None,
            links: None,
            speeds: HashMap::new(),
            network: None,
            auto_net: true,
            net_ready: false,
            net_pending: false,
            page: 0,
            compact: false,
            telemetry: None,
            layout: Default::default(),
            tree: false,
            expanded: Default::default(),
            detailed: false,
            charts: Default::default(),
            paused: false,
            error: false,
            top: false,
            rate: 1,
            default_page: 0,
            query: String::new(),
            sort: 1,
            reverse: false,
            selected: None,
            session: None,
            y: [0; 3],
            limit: [0; 3],
            frame: Frame {
                cpu: f64::NAN,
                memory: f64::NAN,
                gpu: f64::NAN,
                disk: f64::NAN,
                down: f64::NAN,
                up: f64::NAN,
                ..Default::default()
            },
            time: String::new(),
            peak: 0.,
            history: VecDeque::new(),
            range: 60,
            chosen: None,
            metric: 0,
            session_id: archive::id(),
            saved: None,
            totals: HashMap::new(),
            extra: vec![],
            extra_at: 0,
            list_sort: 0,
            descending: false,
            last: 0,
        }
    }
}
impl Model {
    pub fn blocks(&self, action: &Action, context: bool) -> bool {
        self.monitor_only
            && (matches!(
                action,
                Action::Close(..)
                    | Action::Startup(_)
                    | Action::Service(..)
                    | Action::NewTask
                    | Action::Shortcut(true)
                    | Action::DesktopMenu(true)
                    | Action::BootLog
            ) || context
                && matches!(
                    action,
                    Action::Session(_) | Action::Select(_) | Action::Inspect(_)
                ))
    }

    pub fn navigate(&mut self, n: usize) {
        if n > 1 || self.page > 1 {
            self.query.clear()
        }
        self.pid_filter = None;
        self.saved = None;
        self.inspector = None;
        self.integration = false;
        self.page = n;
        if n != 3 {
            self.charts = Default::default();
            self.detailed = false;
        }
        self.y = [0; 3];
        self.session = None;
        self.list_sort = match n {
            4 => 1,
            10 if self.network.is_some() => 7,
            10 => 2,
            _ => 0,
        };
        self.descending = matches!(n, 4 | 10);
        self.extra_at = 0;
        self.extra.clear();
        self.refresh_extra();
    }
    pub fn refresh_extra(&mut self) {
        self.extra = match self.page {
            5 => {
                self.boot = startup::measured();
                system::startups()
            }
            6 => system::users(),
            8 => system::services(),
            _ => return,
        };
        self.extra_at = self.last;
    }
    pub fn accept(&mut self, f: Frame, now: u64, time: String, cores: u32) {
        self.error = false;
        let dt = now.saturating_sub(self.last) as f64 / 1000.;
        self.last = now;
        self.time = time.clone();
        if f.cpu.is_finite() {
            self.peak = self.peak.max(f.cpu);
            // Retain just five leaders, sharing their identity across consecutive samples.
            let mut ranked: Vec<&Row> = Vec::with_capacity(5);
            for r in f.rows.iter().filter(|r| r.cpu > 0.) {
                if ranked.len() == 5 && r.cpu <= ranked[4].cpu {
                    continue;
                }
                let at = ranked.partition_point(|p| p.cpu >= r.cpu);
                ranked.truncate(4);
                ranked.insert(at, r);
            }
            let previous = self.history.back();
            let top = ranked
                .into_iter()
                .map(|r| {
                    let app = previous
                        .and_then(|s| {
                            s.top.iter().find(|e| {
                                key(&e.app) == key(r)
                                    && e.app.path == r.path
                                    && e.app.name == r.name
                            })
                        })
                        .map_or_else(|| std::rc::Rc::new(r.clone()), |e| e.app.clone());
                    CpuLeader { app, cpu: r.cpu }
                })
                .collect();
            let values = [f.cpu, f.memory, f.gpu, f.disk, f.down];
            self.history.push_back(Sample {
                time: time.clone(),
                at: now,
                values,
                top,
            });
            while self
                .history
                .front()
                .is_some_and(|s| now.saturating_sub(s.at) > 3600000)
            {
                self.history.pop_front();
            }
        }
        self.speeds.clear();
        let counts = match self.network.as_mut().map(|t| t.drain()) {
            Some(Ok(data)) => {
                self.net_ready = self.net_ready || !data.is_empty() || now >= 1500;
                Some(data)
            }
            Some(Err(_)) => {
                self.network = None;
                self.net_ready = false;
                if self.sort == 5 {
                    self.sort = if self.layout.widths[1] != 0 { 1 } else { 0 };
                }
                None
            }
            None => None,
        };
        let ticks = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64
            / 100
            + 621355968000000000;
        for r in &f.rows {
            if !r.path.is_empty()
                && ticks >= r.born
                && (80000000..=120000000).contains(&(ticks - r.born))
            {
                self.launch_cost
                    .insert(r.path.to_lowercase(), (r.cpu_ms, r.total_io));
            }
            let k = if r.path.is_empty() { &r.name } else { &r.path };
            let u = if let Some(u) = self.totals.get_mut(k) {
                u
            } else {
                self.totals.entry(k.clone()).or_default()
            };
            if let Some(counts) = &counts {
                let b = counts.get(&r.id).copied().unwrap_or_default();
                if b != (0, 0) && dt > 0. {
                    self.speeds.insert(key(r), network::rates(b, dt));
                }
                *u.bytes.get_or_insert(0) += b.0 + b.1;
            }
            if u.name.is_empty() {
                u.name = r.name.clone()
            }
            if r.cpu.is_finite() {
                u.cpu += r.cpu * dt * cores as f64 / 100.
            }
            if r.io.is_finite() {
                u.io += r.io * dt
            }
            u.peak = u.peak.max(r.ram);
            u.last.clone_from(&time);
        }
        if !self.expanded.is_empty() {
            self.expanded
                .retain(|k| f.rows.iter().any(|r| key(r) == *k));
        }
        self.insights
            .observe(&f, now, &time, &self.speeds, counts.as_ref());
        self.frame = f;
        if self.last.saturating_sub(self.extra_at) >= 5000 && matches!(self.page, 6 | 8) {
            self.refresh_extra()
        }
    }
    pub fn net_mbps(&self, r: &Row) -> f64 {
        self.speeds.get(&key(r)).map_or(0., |v| v[0] + v[1])
    }
    pub fn matching(&self) -> Vec<&Row> {
        let q = self.query.trim().to_lowercase();
        let mut out: Vec<_> = self
            .frame
            .rows
            .iter()
            .filter(|r| {
                self.session.is_none_or(|s| s == r.session)
                    && (q.is_empty()
                        || friendly(&r.name).to_lowercase().contains(&q)
                        || r.name.to_lowercase().contains(&q)
                        || r.id.to_string().contains(&q))
            })
            .collect();
        out.sort_by(|a, b| {
            let order = match self.sort {
                0 => friendly(&b.name)
                    .to_lowercase()
                    .cmp(&friendly(&a.name).to_lowercase()),
                1 => a.cpu.max(-1.).total_cmp(&b.cpu.max(-1.)),
                2 => a.ram.cmp(&b.ram),
                3 => a.io.max(-1.).total_cmp(&b.io.max(-1.)),
                5 => self.net_mbps(a).total_cmp(&self.net_mbps(b)),
                _ => a.gpu.max(-1.).total_cmp(&b.gpu.max(-1.)),
            };
            if self.reverse { order } else { order.reverse() }
        });
        out
    }
    pub fn visible(&self) -> Vec<&Sample> {
        self.history
            .iter()
            .filter(|s| self.last.saturating_sub(s.at) < self.range * 1000)
            .collect()
    }
    pub fn select_sample(&mut self, n: usize) {
        self.chosen = self.visible().get(n).map(|s| s.at);
        self.y[2] = 0
    }
    pub fn scroll(&mut self, id: usize, by: i32) {
        self.y[id] = self.y[id]
            .saturating_add_signed(by as isize)
            .min(self.limit[id]);
    }
    pub fn save(&self) {
        if let Some(path) = settings_path()
            && std::fs::create_dir_all(path.parent().unwrap()).is_ok()
        {
            let _ = std::fs::write(
                path,
                format!(
                    "{} {} {} {} {} {}",
                    self.rate,
                    self.top as usize,
                    self.default_page,
                    self.auto_net as usize,
                    self.auto_updates as usize,
                    self.monitor_only as usize
                ),
            );
        }
    }
    pub fn load(&mut self) {
        self.layout = dashboard::Layout::load();
        if let Some(data) = settings_path().and_then(|p| std::fs::read_to_string(p).ok()) {
            let settings: Vec<_> = data
                .split_whitespace()
                .take(6)
                .map(|s| s.parse::<usize>().unwrap_or(0))
                .collect();
            if let [rate, top, page, ..] = settings[..]
                && rate < RATES.len()
                && page < TITLES.len()
            {
                self.monitor_only = settings.get(5).copied().unwrap_or_default() != 0;
                self.auto_updates = settings.get(4).copied().unwrap_or(1) != 0;
                self.auto_net = settings.get(3).copied().unwrap_or(1) != 0;
                self.rate = rate;
                self.top = top == 1;
                self.default_page = page;
                if self.layout.widths[self.sort] == 0 {
                    self.sort = 0;
                    self.reverse = true;
                }
                self.navigate(page)
            }
        }
    }
}
pub fn settings_path() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|p| std::path::PathBuf::from(p).join("Desktop Foundry/Pulse Native/settings.txt"))
}

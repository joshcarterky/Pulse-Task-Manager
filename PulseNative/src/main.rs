#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments)]
mod archive;
mod counters;
mod dashboard;
mod devices;
mod diagnostics;
mod draw;
mod engine;
mod insights;
mod inspector;
mod integration;
mod meter;
mod model;
mod network;
mod reports;
mod sensors;
mod shortcut;
mod startup;
mod system;
#[cfg(test)]
mod tests;
mod tree;
mod updates;
mod view;
use draw::*;
use engine::{Engine, Frame, Row};
use model::*;
use std::{
    cell::RefCell,
    collections::HashMap,
    mem::zeroed,
    ptr::{null, null_mut},
    sync::mpsc,
    time::Instant,
};
use view::Ui;
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmSetWindowAttribute, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};
fn wide(t: &str) -> Vec<u16> {
    t.encode_utf16().chain([0]).collect()
}
fn cores() -> u32 {
    std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1)
}
const METER_READY: u32 = WM_APP + 8;
const READY: u32 = WM_APP + 5;
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
type Reading = (
    Option<Frame>,
    devices::Readings,
    Option<network::Snapshot>,
    Option<String>,
);
thread_local! {static RESTORE:std::cell::Cell<Option<WINDOWPLACEMENT>>=const{std::cell::Cell::new(None)};}
fn toggle_compact(h: HWND) {
    unsafe {
        let saved = RESTORE.get();
        let entering = saved.is_none();
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..zeroed()
        };
        if entering && GetWindowPlacement(h, &mut placement) == 0 {
            return;
        }
        RESTORE.set(if entering { Some(placement) } else { None });
        APP.with_borrow_mut(|slot| {
            if let Some(a) = slot.as_mut() {
                a.m.compact = entering;
                a.ui.focus = None;
                a.ui.hover = None;
            }
        });
        SetFocus(h);
        if let Some(old) = saved {
            SetWindowPlacement(h, &old);
        } else {
            if IsZoomed(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            let dpi = GetDpiForWindow(h) as i32;
            SetWindowPos(
                h,
                null_mut(),
                0,
                0,
                415 * dpi / 96,
                320 * dpi / 96,
                SWP_NOMOVE | SWP_NOZORDER,
            );
        }
        invalidate(h);
    }
}
struct App {
    m: Model,
    ui: Ui,
    res: Resources,
    edit: HWND,
    edit_layout: Option<(R, u32)>,
    manual_meter: bool,
    meter_rx: Option<mpsc::Receiver<Result<meter::Meter, u32>>>,
    resizing: Option<(usize, usize, i32, i32, dashboard::Layout)>,
    drag: Option<(usize, i32, i32)>,
    rx: mpsc::Receiver<Reading>,
    tx: mpsc::SyncSender<(bool, bool, bool)>,
    busy: bool,
    since: Instant,
    count: usize,
    smoke: bool,
    verify_network: bool,
}

fn invalidate(h: HWND) {
    unsafe {
        InvalidateRect(h, null(), 0);
    }
}
fn elevated(hwnd: HWND, arg: &str) {
    use std::os::windows::ffi::OsStrExt;
    if let Ok(path) = std::env::current_exe() {
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        if unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                hwnd,
                w!("runas"),
                path.as_ptr(),
                wide(arg).as_ptr(),
                null(),
                SW_SHOWNORMAL,
            )
        } as isize
            > 32
        {
            return;
        }
    }
    system::warning(
        hwnd,
        "The elevated window did not open. Pulse is still running with existing permissions.",
    )
}
const UPDATE_DONE: u32 = WM_APP + 7;
static UPDATE_RESULT: std::sync::Mutex<Option<Result<updates::Status, &'static str>>> =
    std::sync::Mutex::new(None);
fn update(hwnd: HWND, automatic: bool) {
    use updates::Status;
    let plan = APP.with_borrow(|s| {
        let m = &s.as_ref()?.m;
        if automatic && !m.auto_updates {
            return None;
        }
        match &m.update {
            Status::Checking | Status::Downloading => None,
            Status::Available(_) if automatic => None,
            Status::Available(r) => Some(Some(r.clone())),
            _ => Some(None),
        }
    });
    let Some(release) = plan else { return };
    if let Some(r) = &release
        && !system::confirm(
            hwnd,
            &format!(
                "Install Pulse {} and restart now? Unsaved monitoring history will be cleared. Save any session you want to keep first.",
                r.version
            ),
        )
    {
        return;
    }
    APP.with_borrow_mut(|s| {
        s.as_mut().unwrap().m.update = if release.is_some() {
            Status::Downloading
        } else {
            Status::Checking
        }
    });
    invalidate(hwnd);
    let handle = hwnd as usize;
    std::thread::spawn(move || {
        let result = match release {
            Some(r) => updates::install(r).map(|_| Status::Idle),
            None => updates::check(),
        };
        *UPDATE_RESULT.lock().unwrap() = Some(result);
        unsafe {
            PostMessageW(handle as HWND, UPDATE_DONE, 0, 0);
        }
    });
}
fn blocked(hwnd: HWND, action: &Action, context: bool) -> bool {
    if APP.with_borrow(|slot| slot.as_ref().is_some_and(|a| a.m.blocks(action, context))) {
        system::warning(
            hwnd,
            "Monitor only is on. Turn it off in Settings to use management actions.",
        );
        return true;
    }
    false
}
fn run_action(hwnd: HWND, action: Action) {
    if blocked(hwnd, &action, false) {
        return;
    }
    if matches!(action, Action::MonitorOnly)
        && APP.with_borrow(|s| s.as_ref().is_some_and(|a| a.m.monitor_only))
        && !system::confirm(
            hwnd,
            "Enable process, service, user and startup changes and memory dumps in Pulse?",
        )
    {
        return;
    }

    unsafe {
        let mut message = None;
        match &action {
            Action::Shortcut(_) | Action::DesktopMenu(_) | Action::RestoreWindows => {
                let result = match action {
                    Action::Shortcut(true)
                        if !system::confirm(
                            hwnd,
                            "Open Pulse with Ctrl+Shift+Esc?\n\nA helper will start at sign-in and stay active after Pulse closes. It checks for this shortcut locally without saving or sending keys.",
                        ) =>
                    {
                        return;
                    }
                    Action::Shortcut(on) => shortcut::change(on),
                    Action::DesktopMenu(on) => integration::set_desktop(on),
                    _ => integration::restore(),
                };
                if let Err(reason) = result {
                    system::warning(hwnd, reason)
                }
                invalidate(hwnd);
                return;
            }
            Action::Compact => {
                toggle_compact(hwnd);
                return;
            }
            Action::Columns => {
                columns(hwnd);
                return;
            }
            Action::Update => {
                update(hwnd, false);
                return;
            }
            Action::Open(name) => {
                system::open(hwnd, name, "");
                return;
            }
            Action::Startup(row) => {
                startup::menu(hwnd, row);
                run_action(hwnd, Action::Refresh);
                return;
            }
            Action::Network => {
                if APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.m.net_pending)) {
                    return;
                }
                let active = APP.with_borrow(|a| a.as_ref().unwrap().m.network.is_some());
                if !active {
                    begin_meter(hwnd, true);
                    invalidate(hwnd);
                    return;
                }
                APP.with_borrow_mut(|s| {
                    let m = &mut s.as_mut().unwrap().m;
                    m.network = None;
                    m.net_ready = false;
                    m.speeds.clear();
                    if m.network.is_none() && m.sort == 5 {
                        m.sort = if m.layout.widths[1] != 0 { 1 } else { 0 };
                    }
                    if m.page == 10 {
                        m.descending = true;
                        m.list_sort = if m.network.is_some() { 7 } else { 2 };
                    }
                });
                invalidate(hwnd);
                return;
            }
            Action::SaveSession => {
                if system::confirm(
                    hwnd,
                    "Save app names and usage totals encrypted for this Windows account? Saving again updates this session. Files stay in the Pulse Native App history folder until you remove them.",
                ) {
                    let result = APP.with_borrow(|a| archive::save(&a.as_ref().unwrap().m));
                    match result {
                        Ok(()) => run_action(hwnd, Action::Saved),
                        Err(e) => system::warning(hwnd, &e),
                    }
                }
                return;
            }
            Action::Saved => {
                let old = APP.with_borrow(|a| a.as_ref().unwrap().m.saved.is_some());
                let saved = if old {
                    None
                } else {
                    match archive::load() {
                        Ok(v) => Some(v),
                        Err(e) => {
                            system::warning(hwnd, &e);
                            return;
                        }
                    }
                };
                APP.with_borrow_mut(|s| {
                    let m = &mut s.as_mut().unwrap().m;
                    m.saved = saved;
                    m.y[0] = 0;
                });
                invalidate(hwnd);
                return;
            }
            Action::BootLog => {
                if system::confirm(
                    hwnd,
                    "Open a separate administrator window to read your most recent Windows sign-in log? Pulse will use matching app paths and CPU and disk usage for startup impact.",
                ) {
                    elevated(hwnd, "--boot-log")
                }
                return;
            }
            Action::NewTask => {
                system::open(
                    hwnd,
                    "explorer.exe",
                    "shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}",
                );
                return;
            }
            Action::Info(text) => {
                system::warning(hwnd, text);
                return;
            }
            Action::Locate(path) => {
                system::open(hwnd, "explorer.exe", &format!("/select,\"{path}\""));
                return;
            }
            Action::Close(r, f) => {
                system::close(hwnd, r, *f);
                return;
            }
            Action::Service(name, start, pid) => {
                if let Some(id) = system::service_menu(hwnd, name, *start, *pid) {
                    run_action(hwnd, Action::FilterPid(7, id));
                    return;
                }
            }
            Action::Reset
                if !system::confirm(
                    hwnd,
                    "Clear this session’s app totals, spike history and memory trends?",
                ) =>
            {
                return;
            }
            _ => {}
        }
        APP.with_borrow_mut(|slot| {
            let Some(a) = slot.as_mut() else { return };
            let m = &mut a.m;
            let before = m.query.clone();
            match action {
                Action::FilterPid(page, pid) => {
                    m.navigate(page);
                    m.pid_filter = Some(pid);
                    a.ui.focus = None;
                }
                Action::Integration => {
                    m.integration = true;
                    a.ui.focus = None;
                }
                Action::Page(i) => {
                    m.navigate(i);
                    a.ui.focus = None
                }
                Action::Tree => {
                    m.tree = !m.tree;
                    m.y[0] = 0;
                }
                Action::Expand(k) => {
                    if !m.expanded.remove(&k) {
                        m.expanded.insert(k);
                    }
                }
                Action::DeviceView => {
                    m.detailed = !m.detailed;
                    m.y[1] = 0;
                }
                Action::Pause => {
                    m.paused = !m.paused;
                    if !m.paused {
                        message = Some(WM_TIMER)
                    }
                }
                Action::Sort(i) => {
                    if m.page <= 1 {
                        m.reverse = if i == m.sort { !m.reverse } else { i == 0 };
                        m.sort = i
                    } else {
                        m.descending = if i == m.list_sort {
                            !m.descending
                        } else {
                            i > 0
                        };
                        m.list_sort = i
                    }
                    m.y[0] = 0;
                }
                Action::Inspect(k) => {
                    if let Some(row) = m.frame.rows.iter().find(|r| key(r) == k) {
                        m.inspector = Some(inspector::Inspection::new(row.clone(), m.y[0]));
                        SetFocus(hwnd);
                        m.y[0] = 0;
                        a.ui.focus = None;
                    }
                }
                Action::Back => {
                    if let Some(i) = m.inspector.take() {
                        m.y[0] = i.scroll;
                    }
                    a.ui.focus = None;
                }
                Action::InsightTab(tab) => {
                    m.insight_tab = tab;
                    m.y[0] = 0;
                    a.ui.focus = None;
                }
                Action::Select(k) => {
                    m.selected = Some(k);
                    if m.page != 1 {
                        m.tree = false;
                        m.navigate(1)
                    }
                    m.y[1] = 0
                }
                Action::Session(i) => {
                    m.navigate(7);
                    m.session = Some(i)
                }
                Action::Range(v) => {
                    if v != 0 {
                        m.range = v
                    }
                    m.chosen = None;
                    m.y[2] = 0
                }
                Action::Metric(v) => {
                    m.metric = v;
                    m.y[1] = 0;
                    if m.page != 3 {
                        m.navigate(3)
                    }
                }
                Action::Pick(i) => m.select_sample(i),
                Action::Reset => {
                    m.insights = Default::default();
                    m.session_id = archive::id();
                    m.totals.clear();
                    if let Some(t) = &mut m.network {
                        let _ = t.drain();
                    }
                }
                Action::Service(..) | Action::Refresh => {
                    m.refresh_extra();
                    message = Some(WM_TIMER)
                }
                Action::Rate(i) => {
                    m.rate = i;
                    SetTimer(hwnd, 1, RATES[i] as u32, None);
                    m.save()
                }
                Action::DefaultPage(i) => {
                    m.default_page = i;
                    m.save()
                }
                Action::AutoUpdates => {
                    m.auto_updates = !m.auto_updates;
                    m.save()
                }
                Action::MonitorOnly => {
                    m.monitor_only = !m.monitor_only;
                    m.save()
                }
                Action::AutoNet => {
                    m.auto_net = !m.auto_net;
                    m.save()
                }
                Action::Top => {
                    m.top = !m.top;
                    SetWindowPos(
                        hwnd,
                        if m.top { HWND_TOPMOST } else { HWND_NOTOPMOST },
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                    m.save()
                }
                Action::Search => {
                    SetFocus(a.edit);
                    SendMessageW(a.edit, 177, 0, -1);
                }
                _ => {}
            }
            if before != m.query {
                SetWindowTextW(a.edit, wide(&m.query).as_ptr());
            }
            invalidate(hwnd);
        });
        if let Some(msg) = message {
            PostMessageW(hwnd, msg, 1, 0);
        }
    }
}
fn columns(h: HWND) {
    let Some(layout) = APP.with_borrow(|s| s.as_ref().map(|a| a.m.layout)) else {
        return;
    };
    unsafe {
        let p = CreatePopupMenu();
        if p.is_null() {
            return;
        }
        let mut pt = zeroed();
        GetCursorPos(&mut pt);
        for (i, label) in dashboard::HEADERS.iter().enumerate().skip(1) {
            let flags = if layout.widths[i] == 0 {
                0
            } else {
                MF_CHECKED
                    | if layout.widths[1..].iter().filter(|v| **v > 0).count() == 1 {
                        MF_GRAYED
                    } else {
                        0
                    }
            };
            AppendMenuW(p, flags, i, wide(label).as_ptr());
        }
        AppendMenuW(p, MF_SEPARATOR, 0, null());
        for (id, label, on) in [
            (6, "Group related processes", layout.grouped),
            (7, "Resource heatmap", layout.heat),
            (8, "Reset columns", false),
        ] {
            AppendMenuW(p, if on { MF_CHECKED } else { 0 }, id, wide(label).as_ptr());
        }
        let choice =
            TrackPopupMenu(p, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null()) as usize;
        DestroyMenu(p);
        APP.with_borrow_mut(|slot| {
            let Some(a) = slot.as_mut() else { return };
            let m = &mut a.m;
            match choice {
                1..=5 => {
                    let w = &mut m.layout.widths[choice];
                    *w = if *w == 0 {
                        layout.widths.iter().sum::<i32>() / 5 + 1
                    } else {
                        0
                    }
                }
                6 => {
                    m.layout.grouped = !layout.grouped;
                    m.tree = false;
                    m.expanded.clear()
                }
                7 => m.layout.heat = !layout.heat,
                8 => m.layout.widths = dashboard::Layout::default().widths,
                _ => return,
            }
            if m.layout.widths[m.sort] == 0 {
                m.sort = 0;
                m.reverse = true
            }
            m.layout.save();
            m.y[0] = 0;
            a.ui.focus = None;
        });
        invalidate(h);
    }
}
fn menu(h: HWND, k: Key) {
    let item = APP.with_borrow(|s| {
        s.as_ref()?
            .m
            .frame
            .rows
            .iter()
            .find(|r| key(r) == k)
            .cloned()
    });
    if let Some(r) = item {
        unsafe {
            let p = CreatePopupMenu();
            let mut pt = zeroed();
            GetCursorPos(&mut pt);
            for (i, (text, enabled)) in [
                ("Inspect process", true),
                ("Show in folder", !r.path.is_empty()),
                ("Request close", system::can_close(&r)),
                ("End task…", system::can_close(&r)),
            ]
            .iter()
            .enumerate()
            {
                AppendMenuW(
                    p,
                    if *enabled { MF_STRING } else { MF_GRAYED },
                    i + 1,
                    wide(text).as_ptr(),
                );
            }
            system::add_actions(p, &r);
            diagnostics::add(p, &r);
            let result =
                TrackPopupMenu(p, TPM_RETURNCMD | TPM_RIGHTBUTTON, pt.x, pt.y, 0, h, null());
            DestroyMenu(p);
            match result {
                1 => run_action(h, Action::Inspect(k)),
                2 => run_action(h, Action::Locate(r.path)),
                3 | 4 => run_action(h, Action::Close(r, result == 4)),
                6 => run_action(h, Action::FilterPid(7, r.id)),
                7 => run_action(h, Action::FilterPid(8, r.id)),
                8 => system::switch_to(h, &r),
                31..=35 => diagnostics::run(h, r, result),
                5 | 10..=14 | 21 | 22 | 99..=163 => system::adjust(h, &r, result),
                _ => {}
            }
        }
    }
}
impl App {
    fn create(h: HWND, smoke: bool) -> Self {
        unsafe {
            let mut m = Model::default();
            let flag = |name: &str| std::env::args().any(|v| v == name);
            if !smoke {
                m.load();
                if flag("--boot-log") {
                    m.navigate(5);
                    if m.boot.as_ref().is_none_or(|v| v.is_empty()) {
                        system::warning(
                            h,
                            "No compatible Windows startup data was available for this account. Estimates will be used where possible.",
                        )
                    }
                } else if flag("--benchmark-devices") {
                    m.navigate(3);
                    m.detailed = true;
                } else {
                    m.net_pending =
                        (m.auto_net || flag("--network-rates")) && !flag("--no-network");
                    if flag("--insights") {
                        m.navigate(11);
                    } else if flag("--windows-integration") {
                        m.navigate(9);
                        m.integration = true;
                    } else if flag("--network") || flag("--network-rates") || m.page == 10 {
                        m.navigate(10);
                    }
                }
            }
            let edit = CreateWindowExW(
                0,
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                0,
                0,
                0,
                0,
                h,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            let (tx, worker) = mpsc::sync_channel::<(bool, bool, bool)>(1);
            let (sender, rx) = mpsc::channel();
            let handle = h as usize;
            std::thread::spawn(move || {
                let mut engine = Engine::default();
                let count = cores();
                let mut metrics: Option<devices::Query> = None;
                let mut sensor = None;
                while let Ok((active, net, gpu)) = worker.recv() {
                    let telemetry = if gpu {
                        let monitor = sensor.get_or_insert_with(sensors::Monitor::open);
                        Some(monitor.as_ref().map_or_else(
                            || "GPU sensors unavailable".to_string(),
                            sensors::Monitor::read,
                        ))
                    } else {
                        sensor = None;
                        None
                    };
                    let sample = engine.sample(count);
                    let detail = if active {
                        metrics.get_or_insert_with(Default::default).read()
                    } else {
                        metrics = None;
                        vec![]
                    };
                    if sender
                        .send((sample, detail, net.then(network::Snapshot::read), telemetry))
                        .is_err()
                    {
                        break;
                    }
                    PostMessageW(handle as HWND, READY, 0, 0);
                }
            });
            SetTimer(h, 1, if smoke { 350 } else { RATES[m.rate] as u32 }, None);
            PostMessageW(h, WM_TIMER, 1, 0);
            if m.top {
                SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
            }
            Self {
                m,
                ui: Ui::default(),
                res: Resources::default(),
                edit,
                edit_layout: None,
                manual_meter: false,
                meter_rx: None,
                resizing: None,
                drag: None,
                rx,
                tx,
                busy: false,
                since: Instant::now(),
                count: 0,
                smoke,
                verify_network: flag("--check-network"),
            }
        }
    }
    fn paint(&mut self, h: HWND) {
        unsafe {
            let mut ps = zeroed();
            let screen = BeginPaint(h, &mut ps);
            let mut r = zeroed();
            GetClientRect(h, &mut r);
            if r.right > 0 && r.bottom > 0 {
                let dc = CreateCompatibleDC(screen);
                let bitmap = CreateCompatibleBitmap(screen, r.right, r.bottom);
                let old = SelectObject(dc, bitmap);
                let scale = GetDpiForWindow(h) as f64 / 96.;
                self.res.scale = scale;
                let mut c = Canvas {
                    dc,
                    res: &mut self.res,
                };
                self.ui.draw(
                    &mut c,
                    &mut self.m,
                    (r.right as f64 / scale).round() as i32,
                    (r.bottom as f64 / scale).round() as i32,
                    cores(),
                );
                let layout = (self.ui.edit, GetDpiForWindow(h));
                if self.ui.edit.2 > 0 && self.edit_layout != Some(layout) {
                    self.edit_layout = Some(layout);
                    let t = c.raw(self.ui.edit);
                    SendMessageW(self.edit, WM_SETFONT, c.res.font(14, 0) as usize, 0);
                    SetWindowPos(
                        self.edit,
                        null_mut(),
                        t.left,
                        t.top,
                        t.right - t.left,
                        t.bottom - t.top,
                        SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                } else if self.ui.edit.2 <= 0 && self.edit_layout.take().is_some() {
                    ShowWindow(self.edit, SW_HIDE);
                }
                BitBlt(screen, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
                SelectObject(dc, old);
                DeleteObject(bitmap);
                DeleteDC(dc);
            }
            EndPaint(h, &ps);
        }
    }
    fn event(
        &mut self,
        h: HWND,
        msg: u32,
        wp: usize,
        lp: isize,
        act: &mut Option<Action>,
    ) -> Option<isize> {
        unsafe {
            let scale = self.res.scale.max(1.);
            let mut pt = POINT {
                x: lp as i16 as i32,
                y: (lp >> 16) as i16 as i32,
            };
            if msg == WM_MOUSEWHEEL {
                ScreenToClient(h, &mut pt);
            }
            let (x, y) = ((pt.x as f64 / scale) as i32, (pt.y as f64 / scale) as i32);
            match msg {
                WM_TIMER => {
                    if self
                        .m
                        .inspector
                        .as_mut()
                        .is_some_and(inspector::Inspection::poll)
                    {
                        invalidate(h);
                    }
                    if self.m.paused
                        && let Some(meter) = self.m.network.as_mut()
                    {
                        let _ = meter.drain();
                    }
                    if !self.busy && !self.m.paused {
                        self.busy = self
                            .tx
                            .try_send((
                                self.m.page == 3,
                                self.m.inspector.is_some()
                                    || self.m.page == 10
                                    || self.m.page == 3 && self.m.metric == 4,
                                self.m.page == 3 && self.m.metric == 2,
                            ))
                            .is_ok()
                    }
                }
                METER_READY => {
                    self.m.net_pending = false;
                    let result = self
                        .meter_rx
                        .take()
                        .and_then(|rx| rx.try_recv().ok())
                        .unwrap_or(Err(ERROR_GEN_FAILURE));
                    match result {
                        Ok(t) => {
                            self.m.network = Some(t);
                            if self.m.page == 10 {
                                self.m.list_sort = 7;
                                self.m.descending = true;
                            }
                            if self.verify_network {
                                std::thread::spawn(meter::loopback_check);
                            }
                        }
                        Err(e) if self.verify_network => {
                            SetWindowTextW(h, wide(&format!("Pulse · Network error {e}")).as_ptr());
                        }
                        Err(e) if self.manual_meter && e != ERROR_CANCELLED => {
                            let hwnd = h as usize;
                            std::thread::spawn(move || {
                                system::warning(
                                    hwnd as HWND,
                                    &format!(
                                        "Windows could not start speed tracking ({e}). Connection counts are still available."
                                    ),
                                )
                            });
                        }
                        Err(_) => {}
                    }
                    invalidate(h);
                }
                READY => {
                    self.busy = false;
                    if let Ok((data, detail, links, telemetry)) = self.rx.try_recv()
                        && !self.m.paused
                    {
                        if let Some(f) = data {
                            self.m.links = links;
                            self.m.telemetry = telemetry;
                            if self.m.page == 3 {
                                self.m.charts.add(detail, &f);
                            }
                            self.m.accept(
                                f,
                                self.since.elapsed().as_millis() as u64,
                                clock(),
                                cores(),
                            );
                            self.count += 1;
                            if self.verify_network
                                && self.m.network.is_some()
                                && self.m.frame.rows.iter().any(|r| {
                                    r.id == std::process::id()
                                        && self
                                            .m
                                            .speeds
                                            .get(&key(r))
                                            .is_some_and(|v| v[0] > 0. && v[1] > 0.)
                                        && self
                                            .m
                                            .totals
                                            .get(&r.path)
                                            .and_then(|u| u.bytes)
                                            .unwrap_or_default()
                                            >= 240000
                                })
                                && self
                                    .ui
                                    .hits
                                    .iter()
                                    .any(|(_, a)| matches!(a, Action::Sort(5)))
                            {
                                SetWindowTextW(
                                    h,
                                    if matches!(self.m.network, Some(meter::Meter::Service(_))) {
                                        w!("Pulse · Network service verified")
                                    } else {
                                        w!("Pulse · Network verified")
                                    },
                                );
                                self.verify_network = false;
                            }
                        } else {
                            self.m.error = true
                        }
                        if self.smoke {
                            if self.m.error {
                                PostQuitMessage(2)
                            }
                            match self.count {
                                1..=12 => {
                                    self.m.navigate(self.count - 1);
                                    if self.count == 2 {
                                        self.m.y[0] = 420
                                    }
                                }
                                13 => {
                                    PostMessageW(h, WM_CLOSE, 0, 0);
                                }
                                _ => {}
                            }
                        }
                        if IsIconic(h) == 0 {
                            invalidate(h)
                        }
                    }
                }
                WM_COMMAND if wp >> 16 == EN_CHANGE as usize => {
                    let mut text = vec![0; GetWindowTextLengthW(self.edit) as usize + 1];
                    let n = GetWindowTextW(self.edit, text.as_mut_ptr(), text.len() as i32);
                    self.m.query = String::from_utf16_lossy(&text[..n as usize]);
                    self.m.y[0] = 0;
                    invalidate(h)
                }
                WM_PAINT => self.paint(h),
                WM_SIZE => invalidate(h),
                WM_MOUSEWHEEL => {
                    let id = self
                        .ui
                        .scrolls
                        .iter()
                        .find(|(r, _)| r.has(x, y))
                        .map(|a| a.1)
                        .unwrap_or(if self.m.page == 2 { 2 } else { 0 });
                    self.m.scroll(id, -((wp >> 16) as i16 as i32));
                    invalidate(h)
                }
                WM_MOUSEMOVE => {
                    if let Some((i, j, width, start, original)) = self.resizing {
                        self.m.layout = original;
                        self.m.layout.resize(i, j, x - start, width);
                        SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE));
                        invalidate(h)
                    } else if let Some((id, offset, extent)) = self.drag {
                        self.m.y[id] = (((y - offset).max(0) as usize * self.m.limit[id])
                            / extent.max(1) as usize)
                            .min(self.m.limit[id]);
                        invalidate(h)
                    } else {
                        let prev = self.ui.hover.and_then(|p| self.ui.hit(p.0, p.1));
                        let next = self.ui.hit(x, y);
                        self.ui.hover = Some((x, y));
                        if prev != next {
                            invalidate(h)
                        }
                        let mut track = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: h,
                            dwHoverTime: 0,
                        };
                        TrackMouseEvent(&mut track);
                        if next.is_some_and(|i| matches!(self.ui.hits[i].1, Action::Resize(..))) {
                            SetCursor(LoadCursorW(null_mut(), IDC_SIZEWE));
                        } else if next.is_some() {
                            SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                        }
                    }
                }
                0x02a3 => {
                    self.ui.hover = None;
                    invalidate(h)
                }
                WM_LBUTTONUP | WM_CAPTURECHANGED => {
                    if self.resizing.take().is_some() {
                        self.m.layout.save();
                        if msg == WM_LBUTTONUP {
                            ReleaseCapture();
                        }
                    }
                    if self.drag.take().is_some() {
                        ReleaseCapture();
                    }
                }
                WM_LBUTTONDOWN | WM_RBUTTONUP => {
                    SetFocus(h);
                    self.ui.focus = None;
                    if let Some(i) = self.ui.hit(x, y) {
                        let (r, mut command) = self.ui.hits[i].clone();
                        match command {
                            Action::Resize(i, j, width) if msg == WM_LBUTTONDOWN => {
                                self.resizing = Some((i, j, width, x, self.m.layout));
                                SetCapture(h);
                                return Some(0);
                            }
                            Action::Scroll(id) => {
                                if let Some(&(bar, _, dy, len)) =
                                    self.ui.bars.iter().find(|b| b.1 == id)
                                {
                                    if y >= bar.1 + dy && y < bar.1 + dy + len {
                                        self.drag = Some((id, y - dy, bar.3 - len));
                                        SetCapture(h);
                                    } else {
                                        self.m.scroll(
                                            id,
                                            if y < bar.1 + dy { -bar.3 } else { bar.3 },
                                        );
                                        invalidate(h)
                                    }
                                }
                                return Some(0);
                            }
                            Action::Pick(n) => {
                                command = Action::Pick(
                                    ((x - r.0) as f64 * (n - 1) as f64 / r.2 as f64).round()
                                        as usize,
                                )
                            }
                            _ => {}
                        }
                        *act = Some(command)
                    }
                }
                WM_KEYDOWN => {
                    let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                    match wp as u16 {
                        0x4D if ctrl => *act = Some(Action::Compact),
                        VK_ESCAPE if !self.m.compact && self.m.inspector.is_some() => {
                            *act = Some(Action::Back)
                        }
                        VK_ESCAPE if self.m.compact => *act = Some(Action::Compact),
                        0x46 if ctrl && self.ui.edit.2 > 0 => *act = Some(Action::Search),
                        0x31..=0x39 if ctrl && !self.m.compact => {
                            *act = Some(Action::Page(wp - 0x31))
                        }
                        VK_F5 => *act = Some(Action::Refresh),
                        VK_ESCAPE => {
                            self.ui.focus = None;
                            SetWindowTextW(self.edit, w!(""));
                            self.m.query.clear();
                            invalidate(h)
                        }
                        VK_TAB if !self.ui.hits.is_empty() => {
                            let n = self.ui.hits.len();
                            let back = GetKeyState(VK_SHIFT as i32) < 0;
                            self.ui.focus = Some(if back {
                                (self.ui.focus.unwrap_or(0) + n - 1) % n
                            } else {
                                self.ui.focus.map_or(0, |i| (i + 1) % n)
                            });
                            invalidate(h)
                        }
                        VK_SPACE | VK_RETURN => {
                            *act = self
                                .ui
                                .focus
                                .and_then(|i| self.ui.hits.get(i))
                                .map(|(_, a)| a.clone())
                                .filter(|a| !matches!(a, Action::Pick(_)))
                        }
                        VK_UP | VK_DOWN | VK_NEXT | VK_PRIOR | VK_HOME | VK_END => {
                            let step = if self.m.page == 0 {
                                view::TOP_HEIGHT
                            } else if self.m.page == 1 {
                                view::ROW_HEIGHT
                            } else {
                                55
                            };
                            let n = match wp as u16 {
                                VK_UP => -step,
                                VK_DOWN => step,
                                VK_NEXT => 400,
                                VK_PRIOR => -400,
                                VK_HOME => -10000000,
                                _ => 10000000,
                            };
                            self.m.scroll(if self.m.page == 2 { 2 } else { 0 }, n);
                            invalidate(h)
                        }
                        _ => return None,
                    }
                }
                _ => return None,
            }
            Some(0)
        }
    }
}
unsafe extern "system" fn wnd(h: HWND, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        match msg {
            WM_TIMER if wp == 9 => {
                SetTimer(h, 9, 24 * 60 * 60 * 1000, None);
                update(h, true);
                return 0;
            }
            UPDATE_DONE => {
                if let Some(result) = UPDATE_RESULT.lock().unwrap().take() {
                    match result {
                        Ok(updates::Status::Idle) => {
                            PostMessageW(h, WM_CLOSE, 0, 0);
                        }
                        r => APP.with_borrow_mut(|s| {
                            if let Some(a) = s.as_mut() {
                                a.m.update = r.unwrap_or_else(updates::Status::Error);
                            }
                        }),
                    }
                    invalidate(h);
                }
                return 0;
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            WM_ERASEBKGND => return 1,
            WM_GETMINMAXINFO => {
                let dpi = GetDpiForWindow(h).max(96) as i32;
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                    x: if RESTORE.get().is_some() { 360 } else { 1010 } * dpi / 96,
                    y: if RESTORE.get().is_some() { 300 } else { 650 } * dpi / 96,
                };
                return 0;
            }
            WM_DPICHANGED => {
                let r = *(lp as *const RECT);
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                return 0;
            }
            WM_CTLCOLOREDIT => {
                SetTextColor(wp as HDC, rgb(FG));
                SetBkColor(wp as HDC, rgb(BG));
                SetDCBrushColor(wp as HDC, rgb(BG));
                return GetStockObject(DC_BRUSH) as isize;
            }
            _ => {}
        }
        let mut action = None;
        let result = APP.with(|slot| {
            slot.try_borrow_mut()
                .ok()?
                .as_mut()?
                .event(h, msg, wp, lp, &mut action)
        });
        if let Some(act) = action {
            if msg == WM_RBUTTONUP {
                if blocked(h, &act, true) {
                    return 0;
                }
                match act {
                    Action::Sort(_) | Action::Resize(..)
                        if APP.with_borrow(|s| s.as_ref().is_some_and(|a| a.m.page <= 1)) =>
                    {
                        columns(h)
                    }
                    Action::Select(k) | Action::Inspect(k) => menu(h, k),
                    Action::Session(id) => system::user_menu(h, id),
                    Action::Startup(row) => run_action(h, Action::Startup(row)),
                    a @ Action::Service(..) => run_action(h, a),
                    _ => {}
                }
            } else {
                run_action(h, act)
            }
        }
        result.unwrap_or_else(|| DefWindowProcW(h, msg, wp, lp))
    }
}
fn activate_after_update(h: HWND) {
    unsafe {
        // The first ShowWindow can inherit a hidden or minimized launch state.
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        } else if IsWindowVisible(h) == 0 {
            ShowWindow(h, SW_SHOW);
        }
        if GetForegroundWindow() != h && SetForegroundWindow(h) == 0 {
            // Respect Windows focus protection. Never pin Pulse above other apps.
            FlashWindowEx(&FLASHWINFO {
                cbSize: size_of::<FLASHWINFO>() as u32,
                hwnd: h,
                dwFlags: FLASHW_TRAY,
                uCount: 3,
                dwTimeout: 0,
            });
        }
    }
}

fn main() {
    use windows_sys::Win32::System::LibraryLoader::{
        LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
    };
    if unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) } == 0 {
        std::process::exit(1)
    }

    if std::env::args().nth(1).as_deref() == Some("--pulse-desktop")
        && shortcut::activate_existing()
    {
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--pulse-shortcut") {
        std::process::exit(shortcut::listen());
    }
    if std::env::args().nth(1).as_deref() == Some("--verify-release") {
        std::process::exit(if updates::verify_published().is_ok() {
            0
        } else {
            3
        })
    }
    if let Some(arg) = std::env::args()
        .nth(1)
        .and_then(|v| v.strip_prefix("--network-helper=").map(str::to_owned))
    {
        let result = arg
            .parse()
            .map_err(|_| ERROR_INVALID_PARAMETER)
            .and_then(meter::helper);
        std::process::exit(result.err().unwrap_or(0) as i32);
    }

    unsafe {
        let smoke = std::env::args().any(|a| a == "--smoke");
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let token = draw::init();
        let com = windows_sys::Win32::System::Com::CoInitializeEx(null(), 2);
        let inst = GetModuleHandleW(null());
        let dpi = GetDpiForSystem() as i32;
        let large = pulse_icon(dpi / 3);
        let small = pulse_icon(dpi / 6);
        let cls = WNDCLASSW {
            hIcon: large,
            lpfnWndProc: Some(wnd),
            hInstance: inst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: w!("PulseNativeWindow"),
            ..zeroed()
        };
        RegisterClassW(&cls);
        let mut area: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        let w = (1390 * dpi / 96).min(area.right - area.left - 12);
        let ht = (880 * dpi / 96).min(area.bottom - area.top - 12);
        let h = CreateWindowExW(
            0,
            cls.lpszClassName,
            wide(concat!("Pulse ", env!("CARGO_PKG_VERSION"))).as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (area.left + area.right - w) / 2,
            (area.top + area.bottom - ht) / 2,
            w,
            ht,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if h.is_null() {
            std::process::exit(1)
        }
        SendMessageW(h, WM_SETICON, ICON_BIG as usize, large as isize);
        SendMessageW(h, WM_SETICON, ICON_SMALL as usize, small as isize);
        DwmSetWindowAttribute(h, 20, (&1i32 as *const i32).cast(), 4);
        let app = App::create(h, smoke);
        APP.with_borrow_mut(|s| *s = Some(app));
        if smoke {
            SetWindowPos(
                h,
                HWND_BOTTOM,
                -32000,
                -32000,
                1200,
                790,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        } else {
            ShowWindow(h, SW_SHOWNORMAL);
            if matches!(
                std::env::args().nth(1).as_deref(),
                Some("--after-update" | "--pulse-desktop")
            ) {
                activate_after_update(h);
            }
            // Automatic tracking never requests elevation.
            UpdateWindow(h);
            if APP.with_borrow(|a| a.as_ref().is_some_and(|a| a.m.net_pending)) {
                begin_meter(h, false);
            }
            if !std::env::args().any(|a| {
                matches!(
                    a.as_str(),
                    "--benchmark-devices" | "--boot-log" | "--check-network" | "--network-helper"
                )
            }) {
                SetTimer(h, 9, 5000, None);
            }
        }
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN
                && msg.hwnd != h
                && (msg.wParam == VK_TAB as usize || msg.wParam == VK_ESCAPE as usize)
            {
                SetFocus(h);
                msg.hwnd = h;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with_borrow_mut(|s| *s = None);
        UnregisterClassW(cls.lpszClassName, inst);
        DestroyIcon(large);
        DestroyIcon(small);
        draw::shutdown(token);
        if com >= 0 {
            windows_sys::Win32::System::Com::CoUninitialize()
        }
        std::process::exit(msg.wParam as i32)
    }
}

unsafe fn begin_meter(h: HWND, manual: bool) {
    unsafe {
        let (tx, rx) = mpsc::channel();
        APP.with_borrow_mut(|a| {
            let app = a.as_mut().unwrap();
            app.meter_rx = Some(rx);
            app.manual_meter = manual;
            app.m.net_pending = true;
        });
        let hwnd = h as usize;
        std::thread::spawn(move || {
            let com = windows_sys::Win32::System::Com::CoInitializeEx(null(), 2);
            let result = if manual {
                meter::Meter::start(hwnd as HWND)
            } else {
                meter::Meter::automatic()
            };
            if com >= 0 {
                windows_sys::Win32::System::Com::CoUninitialize();
            }
            if tx.send(result).is_ok() {
                PostMessageW(hwnd as HWND, METER_READY, 0, 0);
            }
        });
    }
}

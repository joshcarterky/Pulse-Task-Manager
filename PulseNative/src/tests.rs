use super::*;
#[test]
#[ignore = "Requires installer/Check-Foreground.ps1 on an interactive desktop"]
fn update_foreground() {
    let expected: u32 = std::env::var("PULSE_FOREGROUND_TEST_PID")
        .unwrap()
        .parse()
        .unwrap();
    assert_ne!(expected, 0);
    unsafe {
        let window = GetForegroundWindow();
        let mut actual = 0;
        GetWindowThreadProcessId(window, &mut actual);
        assert_eq!(
            actual, expected,
            "updated Pulse did not have foreground focus"
        );
        assert_ne!(IsWindowVisible(window), 0);
        assert_eq!(IsIconic(window), 0);
        for kind in [ICON_SMALL, ICON_BIG] {
            let mut icon = 0;
            assert_ne!(
                SendMessageTimeoutW(
                    window,
                    WM_GETICON,
                    kind as usize,
                    0,
                    SMTO_ABORTIFHUNG,
                    2000,
                    &mut icon
                ),
                0
            );
            assert_ne!(icon, 0);
        }
        assert_eq!(
            GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST,
            0
        );
    }
}

fn fixture() -> Model {
    let mut m = Model::default();
    for n in 0..60 {
        let rows = [
            "chrome", "Discord", "Steam", "Spotify", "explorer", "Code", "Teams", "Notepad",
            "firefox",
        ]
        .iter()
        .enumerate()
        .map(|(i, name)| Row {
            id: 10 + i as u32,
            name: name.to_string(),
            born: 1,
            cpu: if n == 24 && i == 0 {
                76.
            } else {
                (9 - i) as f64
            },
            ram: (9 - i) as u64 * 87123456,
            io: 1.2,
            gpu: i as f64 * 0.2,
            ..Default::default()
        })
        .collect();
        m.accept(
            Frame {
                rows,
                cpu: if n == 24 { 98. } else { 21. + (n % 7) as f64 },
                gpu: 18. + (n % 5) as f64,
                disk: (n % 7) as f64,
                memory: 46. + (n as f64 * 0.2).sin() * 4.,
                down: 30. + (n * 5 % 18) as f64,
                up: 4.,
                total: 17179869184,
            },
            n * 1000,
            format!("12:00:{n:02}"),
            16,
        )
    }
    m
}
#[test]
fn search_sort() {
    let mut m = fixture();
    m.query = "disC".into();
    assert_eq!(m.matching()[0].id, 11);
    m.query = "12".into();
    assert_eq!(m.matching().len(), 1);
    m.query.clear();
    m.sort = 2;
    m.reverse = true;
    assert_eq!(m.matching()[0].id, 18);
}
#[test]
fn session_filter() {
    let mut m = fixture();
    m.session = Some(55);
    assert!(m.matching().is_empty())
}
#[test]
fn history() {
    let mut m = fixture();
    m.select_sample(24);
    assert_eq!(m.chosen, Some(24000));
    assert_eq!(m.visible()[24].top[0].cpu, 76.);
    assert_eq!(m.peak, 98.);
    m.accept(Frame::default(), 3700000, "later".into(), 16);
    assert_eq!(m.history.len(), 1);
}
#[test]
fn totals() {
    let m = fixture();
    assert_eq!(m.totals.len(), 9);
    assert!(m.totals["chrome"].cpu > 0.);
    assert!(m.totals["chrome"].io > 0.);
}
#[test]
fn close_guard() {
    let mut r = Row {
        session: 1,
        id: std::process::id(),
        path: r"C:\Example\App.exe".into(),
        ..Default::default()
    };
    assert!(!system::can_close(&r));
    r.id = 9;
    r.session = 0;
    assert!(!system::can_close(&r))
}
#[test]
fn bounds() {
    let mut m = fixture();
    m.limit[0] = 500;
    m.scroll(0, 1000);
    assert_eq!(m.y[0], 500);
    m.scroll(0, -700);
    assert_eq!(m.y[0], 0)
}
#[test]
fn read_only_lists() {
    assert!(!system::users().is_empty());
    assert!(!system::services().is_empty());
    assert!(system::startups().iter().all(|r| r.len() == 5))
}
#[test]
fn render_screens() {
    unsafe {
        let t = draw::init();
        let mut m = fixture();
        let mut ui = Ui::default();
        std::fs::create_dir_all("work").unwrap();
        for (i, title) in TITLES[..10]
            .iter()
            .chain(
                [
                    "Compact",
                    "Logical CPUs",
                    "Memory detail",
                    "GPU memory",
                    "Disk detail",
                    "Network detail",
                    "Process tree",
                    "Network",
                    "Network graph",
                    "Icons",
                    "Top20",
                    "Mini",
                    "Grouped",
                    "Windows Integration",
                    "Insights",
                    "Spikes",
                    "Growth",
                    "Inspector",
                ]
                .iter(),
            )
            .enumerate()
        {
            m.page = match i {
                10 => 0,
                11..=15 => 3,
                16 => 1,
                17 => 10,
                18 => 3,
                19..=21 => 0,
                22 => 1,
                23 => 9,
                24..=26 => 11,
                27 => 10,
                _ => i,
            };
            m.integration = i == 23;
            if i >= 24 {
                m = fixture();
                m.page = 11;
                m.insight_tab = i - 24;
                m.net_ready = true;
                m.speeds.insert((10, 1), [18.4, 2.5]);
                m.insights.leaders[3] = Some(((10, 1), 20.9));
                m.insights.tracks.get_mut(&(10, 1)).unwrap().transfer = Some([123456789, 3456789]);
                m.frame.rows[0].private = 520 * 1048576;
                if i == 26 {
                    m.insights.tracks.get_mut(&(10, 1)).unwrap().growth = Some((180 * 1048576, 10));
                }
                if i == 27 {
                    m.page = 10;
                    let mut ins = inspector::Inspection::new(m.frame.rows[0].clone(), 0);
                    ins.result = "No local file available".into();
                    m.inspector = Some(ins);
                }
            }
            if i >= 17 {
                m.metric = 4;
                m.list_sort = 2;
                m.descending = true;
                let mut snapshot = network::Snapshot::default();
                for id in 10..15 {
                    snapshot.links.insert(
                        id,
                        network::Links {
                            tcp: 16 - id,
                            local: 1,
                            udp: id % 3,
                        },
                    );
                }
                snapshot.peers.insert(
                    10,
                    vec![
                        "192.0.2.15:443".parse().unwrap(),
                        "[2001:db8::1]:443".parse().unwrap(),
                    ],
                );
                m.links = Some(snapshot);
            }
            if i == 19 {
                m.net_ready = true;
                for (id, n) in [12.43, 0.031, 0., 8.4, 1.2].into_iter().enumerate() {
                    m.speeds.insert((10 + id as u32, 0), [n, 0.]);
                }
                m.sort = 5;

                // A clean Windows runner has no interactive desktop apps to sample.
                m.frame.rows.clear();
                for name in ["Chat", "Editor", "Files", "Browser", "Notes"] {
                    let id = m.frame.rows.len() as u32 + 10;
                    m.frame.rows.push(Row {
                        id,
                        name: name.to_owned(),
                        cpu: 20. - id as f64,
                        ram: 123456789,
                        io: 0.5,
                        gpu: 0.2,
                        ..Default::default()
                    });
                }
            }
            m.compact = i == 21;
            if i == 20 {
                for (j, name) in [
                    "chrome",
                    "Code",
                    "Teams",
                    "Firefox",
                    "Steam",
                    "Notepad",
                    "Photos",
                    "Settings",
                    "Spotify",
                    "OneDrive",
                    "Terminal",
                    "Search",
                    "Calculator",
                    "Clock",
                    "Paint",
                    "Camera",
                    "Outlook",
                    "Store",
                    "Mail",
                    "Calendar",
                    "Weather",
                ]
                .iter()
                .enumerate()
                {
                    let id = 50 + j as u32;
                    m.frame.rows.push(Row {
                        id,
                        born: 2,
                        name: name.to_string(),
                        cpu: 4. / (j + 1) as f64,
                        ram: 842000000 / (j + 1) as u64,
                        io: 0.3,
                        gpu: 0.1,
                        ..Default::default()
                    });
                    m.speeds.insert((id, 2), [2. / (j + 1) as f64, 0.]);
                }
            }
            if i == 22 {
                m = fixture();
                m.page = 1;
                let mut parent = m.frame.rows[1].clone();
                parent.path = r"C:\Example\Discord.exe".into();
                parent.cpu = 22.;
                m.frame.rows[1] = parent.clone();
                for id in 31..=32 {
                    m.frame.rows.push(Row {
                        id,
                        parent: 11,
                        born: 2,
                        cpu: 0.5,
                        ..parent.clone()
                    });
                }
                m.expanded.insert((11, 1));
            }
            if i == 1 {
                m.frame.rows[1].path = r"C:\Example\App.exe".into();
                m.frame.rows[1].session = 1;
            }
            if i == 16 {
                m.tree = true;
                m.frame.rows[1].parent = 10;
                m.frame.rows[2].parent = 10;
                m.expanded.insert((10, 1));
            }
            m.detailed = (11..=15).contains(&i);
            if m.detailed {
                m.metric = i - 11;
                for t in 0..60 {
                    let mut data = vec![];
                    for j in 0..16 {
                        data.push((0, format!("0,{j}"), (t * j % 65 + 5) as f64));
                    }
                    data.extend([
                        (2, "A".into(), 2050. + t as f64),
                        (5, "A".into(), 410.),
                        (3, "0 C:".into(), (t % 12) as f64),
                        (6, "0 C:".into(), 20.),
                        (7, "0 C:".into(), 8.),
                    ]);
                    m.charts.add(data, &m.frame)
                }
            }
            m.selected = Some((11, 1));
            m.chosen = Some(24000);
            m.extra.clear();
            match i {
                5 => m.extra.push(vec![
                    "Example".into(),
                    "Current user".into(),
                    "Enabled".into(),
                    "Example.exe".into(),
                    "Run".into(),
                ]),
                6 => m
                    .extra
                    .push(vec!["Example".into(), "0".into(), "Active".into()]),
                8 => m.extra.push(vec![
                    "Example".into(),
                    "Example service".into(),
                    "Running".into(),
                    "123".into(),
                ]),
                _ => {}
            }
            let (w, h, scale) = match i {
                23 => (990, 610, 1.25),
                21 => (399, 281, 1.),
                0 => (1340, 815, 1.),
                1 => (1100, 680, 1.25),
                2 => (1100, 680, 1.),
                10 => (1010, 610, 1.),
                _ => (1340, 815, 1.),
            };
            let mut res = Resources::default();
            res.scale = scale;
            let (pw, ph) = (res.px(w), res.px(h));
            let dc = CreateCompatibleDC(null_mut());
            let mut info: BITMAPINFO = zeroed();
            let hdr = &mut info.bmiHeader;
            hdr.biSize = 40;
            hdr.biWidth = pw;
            hdr.biHeight = -ph;
            hdr.biPlanes = 1;
            hdr.biBitCount = 32;
            let mut ptr = null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
            assert!(!ptr.is_null());
            let prev = SelectObject(dc, bmp);
            ui.draw(&mut Canvas { dc, res: &mut res }, &mut m, w, h, 16);
            if (24..=26).contains(&i) {
                assert!(
                    ui.hits
                        .iter()
                        .any(|(_, a)| matches!(a, Action::Inspect((10, 1))))
                );
            }
            if i == 27 {
                assert!(ui.hits.iter().any(|(_, a)| matches!(a, Action::Back)));
            }
            if i == 23 {
                let controls: Vec<_> = ui
                    .hits
                    .iter()
                    .filter(|(_, a)| {
                        matches!(
                            a,
                            Action::Page(9)
                                | Action::Shortcut(_)
                                | Action::DesktopMenu(_)
                                | Action::RestoreWindows
                                | Action::Open("Taskmgr.exe")
                        )
                    })
                    .collect();
                // The Settings sidebar item and the Back button both navigate to page 9.
                assert_eq!(controls.iter().filter(|(r, _)| r.0 >= 200).count(), 6);
                for (r, _) in controls {
                    assert!(r.0 + r.2 <= w && r.1 + r.3 <= h);
                }
                m.navigate(9);
                assert!(!m.integration);
            }
            if i == 1 {
                assert!(
                    ui.hits
                        .iter()
                        .any(|(_, a)| matches!(a,Action::Close(r,true) if r.id==11))
                );
            }
            if i == 22 {
                assert!(
                    ui.hits
                        .iter()
                        .any(|(_, a)| matches!(a, Action::Expand((11, 1))))
                );
                assert!(
                    ui.hits
                        .iter()
                        .any(|(_, a)| matches!(a, Action::Select((31, 2))))
                );
            }
            if i == 17 {
                assert!(
                    ui.hits
                        .iter()
                        .any(|(_, a)| matches!(a, Action::Inspect((10, 1))))
                );
                assert!(ui.hits.iter().any(|(_, a)| matches!(a, Action::Network)));
            }
            if matches!(i, 0 | 1 | 10 | 19) {
                assert!(ui.hits.iter().any(|(_, a)| matches!(a, Action::Sort(5))));
            }
            GdiFlush();
            let bytes = std::slice::from_raw_parts(ptr as *const u8, (pw * ph * 4) as usize);
            if i == 21 {
                assert!(ui.hits.iter().any(|(_, a)| matches!(a, Action::Compact)));
            } else {
                assert!(ui.hits.len() >= 11);
            }
            if i == 20 {
                assert_eq!(
                    ui.hits
                        .iter()
                        .filter(|(r, a)| matches!(a, Action::Select(_)) && r.3 == 22)
                        .count(),
                    20
                );
            }

            // A painted surface and actual foreground text, independent of the palette.
            for color in [if i == 21 { BG } else { PANEL }, FG] {
                let bgr = color.to_le_bytes();
                assert!(
                    bytes
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .any(|pixel| pixel[..3] == bgr[..3]),
                    "{title} missing {color:#x}"
                );
            }
            if matches!(i, 0 | 1 | 10 | 19) {
                let rows: Vec<_> = ui
                    .hits
                    .iter()
                    .filter_map(|(r, a)| matches!(a, Action::Select(_)).then_some(*r))
                    .collect();
                assert!(rows.len() >= 2);
                assert_eq!(
                    rows[1].1 - rows[0].1,
                    if i == 1 { view::ROW_HEIGHT } else { 22 }
                );
                assert!(rows.iter().all(|r| r.1 + r.3 <= h - 20));
                assert_eq!(
                    ui.hits
                        .iter()
                        .filter(|(_, a)| matches!(a, Action::Metric(_)))
                        .count(),
                    4
                );
            }
            let mut out = b"BM".to_vec();
            out.extend_from_slice(&(54 + bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&[0, 0, 0, 0, 54, 0, 0, 0]);
            out.extend_from_slice(std::slice::from_raw_parts(
                (&info as *const BITMAPINFO).cast::<u8>(),
                40,
            ));
            out.extend_from_slice(bytes);
            std::fs::write(format!("work/{title}.bmp"), out).unwrap();
            SelectObject(dc, prev);
            DeleteObject(bmp);
            DeleteDC(dc);
        }
        draw::shutdown(t)
    }
}

#[test]
fn network_sort_and_identity() {
    let mut m = fixture();
    m.sort = 5;
    m.speeds.insert((16, 1), [1., 2.]);
    m.speeds.insert((12, 1), [2., 3.]);
    m.speeds.insert((10, 2), [20., 20.]);
    assert_eq!(m.matching()[0].id, 12);
    assert_eq!(m.net_mbps(&m.frame.rows[0]), 0.);
    m.navigate(10);
    assert_eq!(m.list_sort, 2);
}
#[test]
fn archive_disk_fixture() {
    if std::env::var_os("PULSE_TEMP_ARCHIVE").is_none() {
        return;
    }
    let mut m = fixture();
    archive::save(&m).unwrap();
    archive::save(&m).unwrap();
    let folder = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
        .join("Desktop Foundry/Pulse Native/App history");
    let newfile = folder.join(format!("session-{}.dpapi", m.session_id));
    assert!(!std::fs::read(&newfile).unwrap().starts_with(b"Pulse v1"));
    assert!(!newfile.with_extension("tsv").exists());
    let saved = archive::load().unwrap();
    assert_eq!(saved.len(), m.totals.len());
    assert_eq!(saved["chrome"].cpu, m.totals["chrome"].cpu);
    m.session_id = archive::id();
    archive::save(&m).unwrap();
    assert_eq!(
        archive::load().unwrap()["chrome"].cpu,
        2. * m.totals["chrome"].cpu
    );
    std::fs::write(
        folder.join("session-394.tsv"),
        b"Pulse v1\nLegacy\t1\t2\t3\t4\t12:00\n",
    )
    .unwrap();
    assert_eq!(archive::load().unwrap()["legacy"].bytes, Some(4));
}
#[test]
fn archive_on_disk() {
    let dir = std::env::current_dir()
        .unwrap()
        .join("work")
        .join(format!("archive-{}", archive::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::archive_disk_fixture"])
            .env("LOCALAPPDATA", &dir)
            .env("PULSE_TEMP_ARCHIVE", "1")
            .status()
            .unwrap()
            .success()
    );
}

#[test]
#[ignore = "Requires the Windows network provider and read access to this user's Windows startup log"]
fn elevated_integration() {
    use std::net::UdpSocket;
    let mut m = Model::default();
    m.navigate(10);
    m.network = Some(meter::Meter::Local(
        network::Trace::start().expect("network permission"),
    ));
    let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut packet = [0u8; 1200];
    for _ in 0..100 {
        sock.send_to(&packet, sock.local_addr().unwrap()).unwrap();
        sock.recv_from(&mut packet).unwrap();
    }
    std::thread::sleep(std::time::Duration::from_millis(2300));
    let pid = std::process::id();
    m.accept(
        Frame {
            rows: vec![Row {
                id: pid,
                born: 1,
                name: "test".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
        2300,
        clock(),
        cores(),
    );
    let rates = m.speeds[&(pid, 1)];
    assert!(rates[0] > 0. && rates[1] > 0.);
    assert!(m.totals["test"].bytes.unwrap() >= 240000);
    m.network = None;
    let logs = startup::measured().expect("startup log format or permission");
    assert!(!logs.is_empty());
}
#[test]
fn launch_preferences() {
    let m = Model::default();
    assert!(m.auto_net);
    assert!(!m.net_ready);
    let dir = std::env::current_dir()
        .unwrap()
        .join("work")
        .join(format!("prefs-{}", archive::id()));
    let folder = dir.join("Desktop Foundry/Pulse Native");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("settings.txt"), "3 0 0").unwrap();
    assert!(
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "tests::preference_fixture"])
            .env("LOCALAPPDATA", &dir)
            .env("PULSE_PREF_FIXTURE", &dir)
            .status()
            .unwrap()
            .success()
    );
}
#[test]
fn preference_fixture() {
    let Some(root) = std::env::var_os("PULSE_PREF_FIXTURE") else {
        return;
    };
    assert_eq!(std::env::var_os("LOCALAPPDATA").unwrap(), root);
    let mut m = Model::default();
    m.load();
    assert_eq!(m.rate, 3);
    assert!(m.auto_net);
    m.layout.widths[3] = 0;
    m.layout.resize(0, 1, 25, 750);
    m.layout.grouped = false;
    m.layout.heat = false;
    m.layout.save();
    m.monitor_only = true;
    m.auto_net = false;
    m.save();
    let mut next = Model::default();
    next.load();
    assert_eq!(next.layout, m.layout);
    assert!(next.monitor_only);
    assert!(!next.auto_net);
    assert_eq!(next.rate, 3);
}

#[test]
fn compact_window_restores_bounds() {
    unsafe {
        let h = CreateWindowExW(
            0,
            w!("STATIC"),
            w!("Pulse test"),
            WS_OVERLAPPEDWINDOW,
            30,
            30,
            1090,
            670,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!h.is_null());
        let dimensions = || {
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            (r.right - r.left, r.bottom - r.top)
        };
        let original = dimensions();
        toggle_compact(h);
        assert!(RESTORE.get().is_some());
        assert!(dimensions().0 < original.0);
        toggle_compact(h);
        assert!(RESTORE.get().is_none());
        assert_eq!(dimensions(), original);
        DestroyWindow(h);
    }
}

#[test]
fn rolling_cpu_leaders() {
    let mut m = Model::default();
    for n in 0..3 {
        let rows = (1..=12)
            .map(|id| Row {
                id,
                born: if n == 2 { 2 } else { 1 },
                cpu: if id == 12 { 70. + n as f64 } else { id as f64 },
                ..Default::default()
            })
            .collect();
        m.accept(
            Frame {
                rows,
                ..Default::default()
            },
            1000 * n,
            n.to_string(),
            8,
        );
    }
    let h = &m.history;
    assert_eq!(
        h[0].top.iter().map(|x| x.app.id).collect::<Vec<_>>(),
        [12, 11, 10, 9, 8]
    );
    assert_eq!((h[0].top[0].cpu, h[1].top[0].cpu), (70., 71.));
    assert!(std::rc::Rc::ptr_eq(&h[0].top[0].app, &h[1].top[0].app));
    assert!(!std::rc::Rc::ptr_eq(&h[1].top[0].app, &h[2].top[0].app));
}

#[test]
fn monitor_only_limits_actions() {
    let m = Model {
        monitor_only: true,
        ..Default::default()
    };
    for action in [
        Action::Close(Row::default(), true),
        Action::NewTask,
        Action::Startup(vec![]),
        Action::Shortcut(true),
        Action::DesktopMenu(true),
        Action::Service("test".into(), true, None),
        Action::BootLog,
    ] {
        assert!(m.blocks(&action, false) && m.blocks(&action, true));
    }
    for action in [
        Action::Inspect((10, 1)),
        Action::Select((10, 1)),
        Action::Session(2),
    ] {
        assert!(!m.blocks(&action, false) && m.blocks(&action, true));
    }
    for action in [
        Action::Shortcut(false),
        Action::DesktopMenu(false),
        Action::RestoreWindows,
        Action::Open("Taskmgr.exe"),
    ] {
        assert!(!m.blocks(&action, false));
    }
    assert!(!m.blocks(&Action::Update, false));
    assert!(!m.blocks(&Action::Page(1), false));
}

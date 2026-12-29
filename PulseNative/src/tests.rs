use super::*;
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
                19 => 0,
                _ => i,
            };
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
                m.links = Some(snapshot);
            }
            if i == 19 {
                m.net_ready = true;
                for (id, n) in [12.43, 0.031, 0., 8.4, 1.2].into_iter().enumerate() {
                    m.speeds.insert((10 + id as u32, 0), [n, 0.]);
                }
                m.sort = 5;

                // Sample statistics with local icons for the apps shown in the report.
                let live = Engine::default().sample(cores()).unwrap();
                m.frame.rows.clear();
                for name in ["ChatGPT", "Discord", "explorer", "chrome", "Codex"] {
                    if let Some(app) = live
                        .rows
                        .iter()
                        .find(|r| r.name.eq_ignore_ascii_case(name) && !r.path.is_empty())
                    {
                        let id = m.frame.rows.len() as u32 + 10;
                        m.frame.rows.push(Row {
                            id,
                            name: name.to_owned(),
                            path: app.path.clone(),
                            cpu: 20. - id as f64,
                            ram: 123456789,
                            io: 0.5,
                            gpu: 0.2,
                            ..Default::default()
                        });
                    }
                }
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
            if i == 1 {
                assert!(
                    ui.hits
                        .iter()
                        .any(|(_, a)| matches!(a,Action::Close(r,true) if r.id==11))
                );
            }
            if i == 17 {
                assert!(
                    ui.hits
                        .iter()
                        .any(|(_, a)| matches!(a, Action::Select((10, 1))))
                );
                assert!(ui.hits.iter().any(|(_, a)| matches!(a, Action::Network)));
            }
            if matches!(i, 0 | 1 | 10 | 19) {
                assert!(ui.hits.iter().any(|(_, a)| matches!(a, Action::Sort(5))));
            }
            GdiFlush();
            let bytes = std::slice::from_raw_parts(ptr as *const u8, (pw * ph * 4) as usize);
            assert!(ui.hits.len() >= 11);
            assert!(bytes.contains(&255));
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
    let saved = archive::load().unwrap();
    assert_eq!(saved.len(), m.totals.len());
    assert_eq!(saved["chrome"].cpu, m.totals["chrome"].cpu);
    m.session_id = archive::id();
    archive::save(&m).unwrap();
    assert_eq!(
        archive::load().unwrap()["chrome"].cpu,
        2. * m.totals["chrome"].cpu
    );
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
    m.auto_net = false;
    m.save();
    let mut next = Model::default();
    next.load();
    assert!(!next.auto_net);
    assert_eq!(next.rate, 3);
}

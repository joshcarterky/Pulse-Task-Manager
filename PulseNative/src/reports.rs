use super::*;
use insights::{LABELS, UNITS};
use std::fmt::Write;

impl Ui {
    pub fn insights_view(&mut self, c: &mut Canvas, m: &mut Model, w: i32, h: i32) {
        let x = 222;
        let width = w - 266;
        c.card(R(200, 76, w - 222, h - 96));
        let tab = m.insight_tab;
        let growing = m
            .insights
            .tracks
            .values()
            .filter(|t| t.growth.is_some())
            .count();
        for (i, name) in [
            "Right now".into(),
            format!("Spikes   {}", m.insights.spikes.len()),
            format!("Memory growth   {growing}"),
        ]
        .iter()
        .enumerate()
        {
            self.btn(
                c,
                R(x + (i as i32) * width / 3, 96, width / 3 - 6, 38),
                name,
                if i == tab { CYAN } else { FG },
                if i == tab { SELECTED } else { BTN },
                Action::InsightTab(i),
            )
        }
        let frame = &m.frame;
        let pressure = [frame.cpu, frame.memory, frame.gpu, frame.disk]
            .into_iter()
            .any(|v| v >= 85.);
        let heading = match tab {
            1 => "Resource spike history",
            2 => "Possible memory leaks",
            _ if frame.rows.is_empty() => "Waiting for the first sample…",
            _ if m.paused => "Updates paused",
            _ if m.error => "Last sample unavailable",
            _ if frame.memory >= 85. => "Memory is running low",
            _ if frame.cpu >= 85. => "CPU use is high",
            _ if frame.disk >= 85. => "Disk activity is high",
            _ if frame.gpu >= 85. => "Graphics use is high",
            _ if growing > 0 => "Check the Memory growth tab",
            _ if !frame.cpu.is_finite() => "Waiting for CPU data…",
            _ => "No high load in the available readings",
        };
        c.text(
            R(x, 153, width, 31),
            heading,
            20,
            if tab == 0 && pressure { ORANGE } else { FG },
            1,
        );
        let note = match tab {
            1 => {
                "Top process at 25% CPU, 70% GPU, 50 MiB/s I/O, 50 Mbps or +128 MiB private memory per sample. Last 120 events."
            }
            2 => {
                "At least 128 MiB and 20% more private memory, rising in 8 of 10 one-minute intervals. Caching can look similar. Watch before closing."
            }
            _ => {
                "CPU, RAM, GPU and disk are flagged at 85% system use. Choose a process below to inspect it."
            }
        };
        c.label(R(x, 193, width, 46), note, 14, DIM, 0, DT_WORDBREAK);
        let area = R(x, 244, width, h - 283);
        let mut items = Vec::new();
        if tab == 0 {
            for (i, label) in ["CPU", "Memory", "GPU", "Disk", "Network"]
                .iter()
                .enumerate()
            {
                let total = [
                    frame.cpu,
                    frame.memory,
                    frame.gpu,
                    frame.disk,
                    frame.down + frame.up,
                ][i];
                let unit = if i == 4 { " Mbps" } else { "%" };
                let leader = if i == 1 {
                    frame
                        .rows
                        .iter()
                        .max_by_key(|r| r.ram)
                        .map(|r| (key(r), mb(r.ram)))
                } else {
                    let j = i.saturating_sub(1);
                    m.insights.leaders[j].map(|(k, v)| (k, num(v, UNITS[j], 1)))
                };
                let row = leader
                    .as_ref()
                    .and_then(|(k, _)| frame.rows.iter().find(|r| key(r) == *k));
                let desc = if let (Some(r), Some((_, value))) = (row, leader) {
                    format!("{}   ·   {}   ·   PID {}", friendly(&r.name), value, r.id)
                } else if i == 4 && !m.net_ready {
                    "Enable app speeds in Network".into()
                } else {
                    "No active process reading".into()
                };
                let tip = match i {
                    0 if total >= 85. => {
                        "Heavy CPU use can slow other apps. Check the top process first."
                    }
                    1 if total >= 85. => {
                        "Little RAM is free. Save your work before closing unused apps."
                    }
                    2 if total >= 85. => {
                        "Graphics work is heavy. Check games, video and rendering apps."
                    }
                    3 if total >= 85. => {
                        "Disk is busy. Check transfers or updates. Process I/O includes other devices."
                    }
                    0 => "Highest share of total CPU time",
                    1 => "Largest working set in physical RAM",
                    2 => "Highest GPU engine reading",
                    3 => "Busiest process by I/O, including devices other than disk",
                    _ => "Download and upload combined. Process rates include local traffic.",
                };
                items.push((
                    label.to_string(),
                    num(total, unit, 1),
                    desc,
                    tip.to_owned(),
                    row.map(key),
                    if total >= 85. && i != 4 {
                        ORANGE
                    } else {
                        INKS[i]
                    },
                ));
            }
        } else if tab == 1 {
            for s in &m.insights.spikes {
                let live = frame.rows.iter().any(|r| key(r) == s.key);
                items.push((
                    LABELS[s.metric].into(),
                    num(s.peak, UNITS[s.metric], 1),
                    format!("{}   ·   PID {}", friendly(&s.name), s.key.0),
                    format!(
                        "Peak at {}   ·   {}",
                        s.time,
                        if live {
                            "Inspect running process"
                        } else {
                            "Process ended"
                        }
                    ),
                    live.then_some(s.key),
                    ORANGE,
                ))
            }
        } else {
            let mut growth: Vec<_> = frame
                .rows
                .iter()
                .filter_map(|r| Some((m.insights.tracks.get(&key(r))?.growth?, r)))
                .collect();
            growth.sort_by_key(|((d, _), _)| std::cmp::Reverse(*d));
            for ((delta, minutes), r) in growth {
                items.push((
                    "Private memory".into(),
                    format!("+{}", mb(delta)),
                    format!("{}   ·   PID {}", friendly(&r.name), r.id),
                    format!(
                        "{} private memory now   ·   Growth over {minutes} minutes",
                        mb(r.private)
                    ),
                    Some(key(r)),
                    PURPLE,
                ));
            }
        }
        let step = if tab == 0 {
            (area.3 / 5).clamp(65, 96)
        } else {
            67
        };
        self.bar(c, m, area, 0, step * items.len() as i32);
        let clip = c.clip(area);
        if items.is_empty() {
            c.text(
                R(x, area.1 + 12, width, 32),
                if tab == 1 {
                    "No spikes recorded this session."
                } else {
                    "No sustained growth detected. A full trend takes about 10 minutes."
                },
                15,
                DIM,
                0,
            );
        }
        for (i, (label, value, title, tip, target, color)) in items.iter().enumerate() {
            let y = area.1 + i as i32 * step - m.y[0] as i32;
            if y + step <= area.1 || y >= area.1 + area.3 {
                continue;
            }
            let r = R(x, y, width - 14, step - 4);
            if target.is_some() && self.hot(r) {
                c.rect(r, HOVER, HOVER, 5)
            }
            c.fill(R(x, y + 8, 3, step - 21), *color);
            c.text(R(x + 15, y + 3, 142, 24), label, 13, DIM, 0);
            c.text(R(x + 15, y + 25, 150, 29), value, 17, *color, 1);
            c.text(R(x + 174, y + 3, width - 221, 25), title, 16, FG, 1);
            c.text(R(x + 174, y + 29, width - 210, 24), tip, 13, DIM, 0);
            if let Some(k) = target {
                c.center(R(x + width - 41, y, 24, step - 5), "›", 19, DIM, 0);
                let start = y.max(area.1);
                self.hits.push((
                    R(x, start, r.2, (y + step - 4).min(area.1 + area.3) - start),
                    Action::Inspect(*k),
                ))
            }
        }
        c.restore(clip);
    }

    pub fn inspect_view(&mut self, c: &mut Canvas, m: &mut Model, w: i32, h: i32) {
        let Some(ins) = &m.inspector else { return };
        let k = key(&ins.row);
        let live = m.frame.rows.iter().find(|r| key(r) == k);
        let r = live.unwrap_or(&ins.row);
        let x = 224;
        let width = w - 270;
        c.card(R(200, 76, w - 222, h - 96));
        self.btn(
            c,
            R(w - 194, 96, 147, 36),
            "Back   Esc",
            FG,
            BTN,
            Action::Back,
        );
        c.app_icon(R(x, 98, 36, 36), r);
        c.text(R(x + 52, 91, width - 215, 30), friendly(&r.name), 21, FG, 1);
        c.text(
            R(x + 52, 124, width - 210, 23),
            &format!(
                "PID {}   ·   Parent PID {}   ·   {}",
                r.id,
                r.parent,
                if live.is_none() {
                    "Ended · opening snapshot"
                } else if m.paused {
                    "Paused"
                } else {
                    "Running"
                }
            ),
            13,
            DIM,
            0,
        );
        let mut sections = vec![
            (
                "Typical purpose by filename",
                format!(
                    "{}\n{}",
                    explain(&r.name),
                    if live.is_some() {
                        dashboard::insight(m, r)
                    } else {
                        "Process ended. Showing its readings when you opened the inspector.".into()
                    }
                ),
            ),
            (
                "Resource use",
                format!(
                    "CPU {}     RAM {}     Private {}     GPU {}     I/O {}     Threads {}     Handles {}",
                    num(r.cpu, "%", 1),
                    mb(r.ram),
                    mb(r.private),
                    num(r.gpu, "%", 1),
                    num(r.io, " MiB/s", 1),
                    r.threads,
                    r.handles
                ),
            ),
            (
                "File on disk",
                if r.path.is_empty() {
                    "Location unavailable".into()
                } else {
                    r.path.clone()
                },
            ),
            (
                "Signature & publisher",
                format!(
                    "{}\nEmbedded signatures only. No online revocation check. A signature does not guarantee safety.",
                    ins.result
                ),
            ),
        ];
        if live.is_some() {
            let rate = m.speeds.get(&k).copied().unwrap_or_default();
            let mut net = if m.net_ready {
                format!(
                    "Download {:.3} Mbps     Upload {:.3} Mbps",
                    rate[0], rate[1]
                )
            } else {
                "App speeds unavailable".into()
            };
            if let Some([d, u]) = m.insights.tracks.get(&k).and_then(|t| t.transfer) {
                let _ = write!(
                    net,
                    "\nReceived {:.2} MiB     Sent {:.2} MiB     ·   Tracked this session, including local traffic",
                    d as f64 / 1048576.,
                    u as f64 / 1048576.
                );
            }
            sections.push(("Network", net));
            let mut peers = String::new();
            if let Some(s) = &m.links {
                let a = s.links.get(&r.id).copied().unwrap_or_default();
                let _ = write!(
                    peers,
                    "{} remote TCP   ·   {} loopback TCP   ·   {} UDP ports   ·   UDP peers unavailable",
                    a.tcp, a.local, a.udp
                );
                if s.partial {
                    peers.push_str("\nWindows returned partial connection data.")
                }
                if let Some(list) = s.peers.get(&r.id) {
                    for addr in list {
                        let _ = write!(peers, "\n{addr}");
                    }
                    if a.tcp + a.local > list.len() as u32 {
                        peers.push_str("\nShowing the first 64 connections.")
                    }
                }
            } else {
                peers.push_str("Waiting for connection data…")
            }
            sections.push(("Established TCP peers", peers));
        }
        let area = R(x, 167, width, h - 211);
        let clip = c.clip(area);
        let mut y = area.1 - m.y[0] as i32;
        for (label, text) in sections {
            c.fill(R(x, y, width - 17, 1), LINE);
            c.text(R(x, y + 7, width - 20, 26), label, 15, CYAN, 1);
            let rect = R(x, y + 36, width - 25, 4000);
            let height = c.label(
                rect,
                &text,
                14,
                FG,
                0,
                DT_CALCRECT | DT_WORDBREAK | DT_EDITCONTROL,
            );
            c.label(
                R(x, y + 36, width - 25, height + 5),
                &text,
                14,
                FG,
                0,
                DT_WORDBREAK | DT_EDITCONTROL,
            );
            y += height + 53;
        }
        c.restore(clip);
        self.bar(c, m, area, 0, y - area.1 + m.y[0] as i32);
    }
}

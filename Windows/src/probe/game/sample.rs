//! Collect an isolated child window's actual hit targets by command.
//! The parent can click a control even if it moves into a popup or a second row.
use super::*;

pub fn sample(a: &App, phase: u32) {
    use player::Profile;
    let Some(ref page) = a.current().page else {
        return;
    };
    let Some(player) = a.player.as_ref() else {
        return;
    };
    let processes = page.test_process_ids().unwrap_or_default();
    let members = a.game_job.as_ref().map_or(0, |job| {
        processes.iter().filter(|&&pid| job.contains(pid)).count()
    });
    let job = a
        .game_job
        .as_ref()
        .and_then(|j| j.read_limit().ok().flatten());
    let buttons = [
        (Button::Focus, Action::SetProfile(Profile::Focus)),
        (Button::Afk, Action::SetProfile(Profile::Afk)),
        (Button::Pause, Action::SetProfile(Profile::Pause)),
        (Button::Settings, Action::Show(Panel::Profiles)),
        (Button::Cpu, Action::GameCpu),
        (Button::PopOut, Action::PopOut),
        (Button::FocusDock, Action::FocusDock),
        (Button::Close, Action::CloseCurrent),
        (Button::Cancel, Action::ExitPanel),
        (Button::Confirm, Action::Apply),
        (Button::Usage, Action::Show(Panel::GameUsage)),
        (Button::Bitwarden, Action::Bitwarden),
        (Button::Volume, Action::Show(Panel::Volume)),
    ];
    let front = a
        .popup
        .as_ref()
        .filter(|p| a.panel.floating() && p.in_front(a.hwnd));
    let hits = buttons
        .iter()
        .filter_map(|(button, cmd)| {
            let popup = front.and_then(|p| p.target(cmd));
            let r = popup.or_else(|| {
                a.hits
                    .iter()
                    .find_map(|(r, action)| (cmd == action).then_some(*r))
            })?;
            Some((
                *button,
                Target {
                    x: (r.mid() as f32 * a.scale).round() as i32,
                    y: (r.cy() as f32 * a.scale).round() as i32,
                    popup: popup.is_some(),
                },
            ))
        })
        .collect();
    let b = a.bounds();
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(a.hwnd, &mut r);
    }
    let m = Status {
        phase,
        job,
        processes,
        members,
        ticket: a.current().ticket,
        profile: a.base.file_name().unwrap().to_string_lossy().into_owned(),
        frames: a
            .current()
            .title
            .strip_prefix("Orbit frame ")
            .and_then(|s| s.parse().ok())
            .unwrap_or(0),
        mode: player.mode.name().into(),
        windowed: a.fullscreen.is_none()
            && unsafe {
                let style = GetWindowLongPtrW(a.hwnd, GWL_STYLE) as u32;
                let frame = WS_CAPTION | WS_THICKFRAME | WS_MAXIMIZEBOX;
                style & frame.0 == frame.0 && style & WS_CHILD.0 == 0 && !IsZoomed(a.hwnd).as_bool()
            },
        borderless: a.fullscreen.as_ref().is_some_and(|s| s.borderless),
        dock: a.game.docked(),
        hidden: a.minimized,
        screen: a.display.held(),
        running: page.check_bounds(b) && page.check_profile(true, false, false, false),
        paused: page.check_profile(false, true, true, true),
        afk: page.check_profile(false, true, true, false),
        options: a.panel == Panel::Profiles
            && a.popup
                .as_ref()
                .is_some_and(|p| p.in_front(a.hwnd) && p.target(&Action::GameCpu).is_some()),
        usage_ready: usage::ready(a, 1),
        bitwarden: a.panel == Panel::Bitwarden
            && a.popup
                .as_ref()
                .is_some_and(|p| p.in_front(a.hwnd) && p.target(&Action::Apply).is_some()),
        volume: a.panel == Panel::Volume
            && a.popup.as_ref().is_some_and(|p| {
                p.in_front(a.hwnd)
                    && p.target(&Action::Sound(music::Control::Level(40)))
                        .is_some()
            }),
        measuring: a.usage.next.is_some(),
        next_binding: crate::commands::Tool::NextPane
            .spec()
            .and_then(|cmd| a.prefs.binding(cmd)),
        timer_running: player.countdown.is_some(),
        afk_controls: a.hits.iter().any(|(_, cmd)| cmd.requires_standalone_play())
            || a.popup.as_ref().is_some_and(|p| p.offers_afk()),
        confirming: a.panel == Panel::LeavePlay,
        cues: a.timer_voice.rendered,
        bounds: [b.left, b.top, b.right, b.bottom],
        size: [r.right, r.bottom],
        hits,
    };
    let _ = model::write_atomic(&path(std::process::id()), &serde_json::to_vec(&m).unwrap());
    if phase == 337 && m.running {
        let _ = page.test_preview(
            &Path::new("test-results").join(format!("play-{}.png", std::process::id())),
        );
    }
    if phase == 364 && a.afk_available() && m.running && !m.timer_running {
        use player::TimerCommand as C;
        for cmd in [C::Open, C::Preset(300), C::Save] {
            post(a.hwnd, Event::Action(Action::Timer(cmd)));
        }
    }
    if phase == 1101 && m.dock && m.running && a.can_cycle_panes() && a.active {
        if let Some(action) = a.prefs.key_action(keys::key(0x75)) {
            post(a.hwnd, Event::Action(action));
        }
    }
    if phase == 338 && m.dock && m.running {
        for cmd in [
            Action::AfkKey,
            Action::Timer(player::TimerCommand::Open),
            Action::SetProfile(Profile::Afk),
        ] {
            post(a.hwnd, Event::Action(cmd));
        }
    }
    if phase == 385 && m.usage_ready {
        if let Some(p) = &a.popup {
            unsafe {
                capture(p.hwnd, Path::new("test-results/game-usage-dock.bmp"));
            }
        }
    }
    if phase == 343 && m.options {
        unsafe {
            capture(
                a.popup.as_ref().unwrap().hwnd,
                Path::new("test-results/game-options.bmp"),
            );
        }
    }
    if (phase == 387 && m.bitwarden) || (phase == 389 && m.volume) {
        if let Some(p) = &a.popup {
            let name = if m.bitwarden {
                "dock-bitwarden"
            } else {
                "dock-volume"
            };
            unsafe {
                capture(
                    p.hwnd,
                    &Path::new("test-results").join(format!("{name}.bmp")),
                );
            }
        }
    }
}

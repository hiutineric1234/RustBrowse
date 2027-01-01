//! Only a visible Game usage panel schedules work. The Play window computes
//! its own totals. The regular browser attributes only matching renderers.
use super::*;
use crate::{
    chromium::usage::{self as web, Renderer},
    player::usage::{Report, Sampler},
};

const INTERVAL: Duration = Duration::from_secs(2);
pub const ROW: i32 = 91;
pub const TOP_PAD: i32 = 52;
pub const FOOTER: i32 = 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Play,
    Tab(u64),
}

#[derive(Clone, Copy)]
pub struct Row {
    pub target: Target,
    pub mode: Option<Profile>,
    pub shared: bool,
    pub report: Option<Report>,
}
impl Row {
    fn new(target: Target, mode: Option<Profile>) -> Self {
        Self {
            target,
            mode,
            shared: false,
            report: None,
        }
    }
}

#[derive(Default)]
pub struct Monitor {
    pub rows: Vec<Row>,
    pub next: Option<Instant>,
    sampler: Sampler,
    serial: u64,
    pending: Option<(u64, Instant)>,
    remote: Option<game::Peer>,
    pending_remote: bool,
    last_play: Option<(Instant, Report)>,
}

impl Monitor {
    fn stop(&mut self) {
        if self.next.is_some() {
            // Never reuse a completion token when the popup closes and reopens.
            *self = Self {
                serial: self.serial,
                ..Default::default()
            };
        }
    }
    fn measure_inline(&mut self, owners: &[(u64, Option<u32>)], renderers: &[Renderer]) {
        let mut groups = Vec::with_capacity(owners.len());
        let mut shared = Vec::with_capacity(owners.len());
        for &(_, frame) in owners {
            let mut ids = Vec::new();
            let mut overlap = false;
            if let Some(frame) = frame {
                for renderer in renderers.iter().filter(|p| p.owners.contains(&frame)) {
                    ids.push(renderer.pid);
                    overlap |= renderer.owners.len() != 1;
                }
            }
            groups.push(ids);
            shared.push(overlap);
        }
        let reports = self.sampler.measure(&groups);
        for (i, &(id, _)) in owners.iter().enumerate() {
            if let Some(row) = self.rows.iter_mut().find(|r| r.target == Target::Tab(id)) {
                row.shared = shared[i];
                row.report = Some(reports[i]);
            }
        }
    }
}

impl App {
    pub(crate) fn usage_top(&self) -> i32 {
        if self.game.docked() && self.h < self.header() + TOP_PAD + ROW + FOOTER + 18 {
            7
        } else {
            self.header() + 7
        }
    }
    pub(crate) fn usage_height(&self) -> i32 {
        let count = self.usage.rows.len().clamp(1, 5) as i32;
        (TOP_PAD + ROW * count + FOOTER).min(self.h - self.usage_top() - 11)
    }
    pub(crate) fn usage_rows(&self) -> usize {
        ((self.usage_height() - TOP_PAD - FOOTER) / ROW).max(1) as usize
    }
    fn usage_visible(&self) -> bool {
        self.panel == Panel::GameUsage
            && !self.minimized
            && !self.private
            && !self.game.hidden()
            && unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    // One shared baseline in the dedicated process, even if the main window
    // and the Play window both ask for a reading at the same time.
    pub(super) fn play_report(&mut self) -> Report {
        if !self.isolated || self.private {
            return Report::default();
        }
        let now = Instant::now();
        if let Some((_, last)) = self
            .usage
            .last_play
            .filter(|(at, _)| now.duration_since(*at) < Duration::from_millis(900))
        {
            return last;
        }
        let report = if let Some(ids) = self
            .renderer
            .env
            .as_ref()
            .and_then(|env| web::play_processes(env).ok())
        {
            self.usage.sampler.measure(&[ids])[0]
        } else {
            Report::default()
        };
        self.usage.last_play = Some((now, report));
        report
    }

    pub(super) fn usage_schedule(&mut self, now: Instant) -> Option<u32> {
        if !self.usage_visible() {
            self.usage.stop();
            return None;
        }
        if self
            .usage
            .next
            .is_none_or(|at| now + Duration::from_millis(5) >= at)
        {
            self.usage.next = Some(now + INTERVAL);
            self.sample_games(now);
        }
        // A constant interval lets the existing HWND timer keep running.
        // A decreasing delay re-armed SetTimer on every animated title event.
        Some(INTERVAL.as_millis() as u32)
    }

    fn sample_games(&mut self, now: Instant) {
        let previous = std::mem::take(&mut self.usage.rows);
        if self.isolated {
            let mut row = Row::new(Target::Play, self.player.as_ref().map(|p| p.mode));
            row.report = Some(self.play_report());
            self.usage.rows.push(row);
        } else {
            let peer = self.game.existing();
            if let Some(peer) = peer {
                let mut row = Row::new(Target::Play, None);
                if self
                    .usage
                    .remote
                    .is_some_and(|p| p.pid == peer.pid && p.hwnd == peer.hwnd)
                {
                    if let Some(old) = previous.first().filter(|r| r.target == Target::Play) {
                        row = *old;
                        if self.usage.pending_remote {
                            row.report = Some(Report::default());
                        }
                    }
                }
                self.usage.pending_remote = peer.send(self.hwnd, game::Signal::Usage);
                if !self.usage.pending_remote {
                    row.report = Some(Report::default());
                }
                self.usage.rows.push(row);
            }
            self.usage.remote = peer;
            // Exclude the regular page temporarily held during a Play launch.
            // It is a sleeping copy, not another running game.
            let mut inline = Vec::new();
            for (i, t) in self.tabs.iter().enumerate() {
                let mode = if i == self.sel {
                    self.player.as_ref().map(|p| p.mode)
                } else {
                    t.parked.filter(|_| !t.held_for_game)
                };
                if let Some(mode) = mode.filter(|_| !t.url.is_empty()) {
                    let mut row = previous
                        .iter()
                        .find(|r| r.target == Target::Tab(t.id))
                        .copied()
                        .unwrap_or_else(|| Row::new(Target::Tab(t.id), Some(mode)));
                    row.mode = Some(mode);
                    inline.push(row);
                }
            }
            inline.sort_by_key(|r| r.target != Target::Tab(self.current().id));
            let has_inline = !inline.is_empty();
            self.usage.rows.extend(inline);
            if has_inline
                && self
                    .usage
                    .pending
                    .is_none_or(|(_, at)| now.duration_since(at) >= INTERVAL * 2)
            {
                self.usage.serial = self.usage.serial.wrapping_add(1);
                let serial = self.usage.serial;
                self.usage.pending = Some((serial, now));
                if !self
                    .renderer
                    .env
                    .as_ref()
                    .is_some_and(|env| web::request_renderers(env, self.hwnd, serial).is_ok())
                {
                    self.receive_renderers(serial, None);
                }
            }
        }
        if previous.len() != self.usage.rows.len() {
            self.scroll = self
                .scroll
                .min(self.usage.rows.len().saturating_sub(self.usage_rows()));
            self.position_popup();
        }
        self.refresh_usage();
    }

    fn refresh_usage(&self) {
        if let Some(p) = &self.popup {
            p.refresh();
        }
    }
    pub(super) fn receive_renderers(&mut self, id: u64, list: Option<Vec<Renderer>>) {
        if !self.usage_visible() || !self.usage.pending.is_some_and(|(seq, _)| seq == id) {
            return;
        }
        self.usage.pending = None;
        let owners: Vec<_> = self
            .usage
            .rows
            .iter()
            .filter_map(|r| {
                let Target::Tab(id) = r.target else {
                    return None;
                };
                let frame = self
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .and_then(|t| t.page.as_ref())
                    .and_then(|p| p.main_frame());
                Some((id, frame))
            })
            .collect();
        self.usage
            .measure_inline(&owners, list.as_deref().unwrap_or_default());
        self.refresh_usage();
    }
    pub(super) fn receive_play_usage(&mut self, from: HWND, word: usize) {
        if !self.usage_visible()
            || self.isolated
            || !self.usage.pending_remote
            || !self
                .usage
                .remote
                .is_some_and(|p| p.hwnd == from && p.alive())
        {
            return;
        }
        let Some((report, mode)) = unpack(word) else {
            return;
        };
        if let Some(row) = self
            .usage
            .rows
            .first_mut()
            .filter(|r| r.target == Target::Play)
        {
            row.mode = mode;
            row.report = Some(report);
            self.usage.pending_remote = false;
            self.refresh_usage();
        }
    }
}

// The two Sable windows exchange only a bounded 32-bit display value. No
// pointers, tab titles, URLs, process handles or browser data cross processes.
pub(super) fn pack(report: Report, mode: Option<Profile>) -> usize {
    let mode = match mode {
        Some(Profile::Focus) => 1,
        Some(Profile::Afk) => 2,
        Some(Profile::Pause) => 3,
        None => 0,
    };
    let cpu = report.cpu.unwrap_or(1023) as usize;
    let mib = report.mib.filter(|&m| m < 0x3ffff).unwrap_or(0x3ffff) as usize;
    cpu | (mib << 10)
        | ((report.committed as usize) << 28)
        | ((report.partial as usize) << 29)
        | (mode << 30)
}
fn unpack(word: usize) -> Option<(Report, Option<Profile>)> {
    let value = u32::try_from(word).ok()?;
    let cpu = (value & 1023) as u16;
    let mib = (value >> 10) & 0x3ffff;
    let mode = match value >> 30 {
        1 => Some(Profile::Focus),
        2 => Some(Profile::Afk),
        3 => Some(Profile::Pause),
        _ => None,
    };
    if cpu > 1000 && cpu != 1023 {
        return None;
    }
    Some((
        Report {
            cpu: (cpu != 1023).then_some(cpu),
            mib: (mib != 0x3ffff).then_some(mib),
            committed: value & (1 << 28) != 0,
            partial: value & (1 << 29) != 0,
        },
        mode,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_play_messages_distinguish_zero_from_missing_values() {
        for mode in [
            None,
            Some(Profile::Focus),
            Some(Profile::Afk),
            Some(Profile::Pause),
        ] {
            for report in [
                Report::default(),
                Report {
                    cpu: Some(0),
                    mib: Some(0),
                    ..Default::default()
                },
                Report {
                    cpu: Some(1000),
                    mib: Some(12345),
                    committed: true,
                    partial: true,
                },
            ] {
                assert_eq!(unpack(pack(report, mode)), Some((report, mode)));
            }
        }
        assert!(unpack(1022).is_none());
    }
    #[test]
    fn attribution_matches_by_frame_and_never_substitutes_the_browser() {
        let mut monitor = Monitor::default();
        for id in 1..=3 {
            monitor
                .rows
                .push(Row::new(Target::Tab(id), Some(Profile::Focus)));
        }
        let owners = [(1, Some(713)), (2, Some(411)), (3, None)];
        let pid = std::process::id();
        monitor.measure_inline(
            &owners,
            &[
                Renderer {
                    pid,
                    owners: vec![713, 88],
                },
                Renderer {
                    pid,
                    owners: vec![211],
                },
            ],
        );
        assert!(monitor.rows[0].shared);
        assert!(monitor.rows[0].report.unwrap().mib.is_some());
        assert_eq!(monitor.rows[1].report, Some(Report::default()));
        assert_eq!(monitor.rows[2].report, Some(Report::default()));
        monitor.measure_inline(
            &owners,
            &[Renderer {
                pid,
                owners: vec![713],
            }],
        );
        assert!(!monitor.rows[0].shared);
        monitor.next = Some(Instant::now());
        monitor.serial = 7;
        monitor.pending = Some((7, Instant::now()));
        monitor.stop();
        assert!(monitor.rows.is_empty() && monitor.next.is_none() && monitor.pending.is_none());
        assert_eq!(monitor.serial, 7);
    }
}

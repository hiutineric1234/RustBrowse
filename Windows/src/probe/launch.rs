//! Select a log file and its initial phase together. Each process handles one
//! scenario. A resume flag can only reuse a disposable test folder.
pub(super) struct Scenario {
    pub log: &'static str,
    pub phase: u32,
    pub resume_path: Option<&'static str>,
    pub addon: bool,
}

impl Scenario {
    pub(super) fn select(
        args: &[String],
        private: bool,
        isolated: bool,
        playing: bool,
        resume: bool,
    ) -> Self {
        let has = |name: &str| args.iter().any(|arg| arg == name);
        let addon = !resume && !private && has("--try-addon");
        let panes = has("--panes-only");
        let six = has("--six-only");
        let groups = has("--groups-only");
        let (log, phase) = if addon {
            ("extension-test.log", 201)
        } else if private {
            ("incognito.log", 90)
        } else if has("--overlay-only") && !resume && !playing {
            ("overlay.log", 1500)
        } else if has("--canvas-only") && !resume && !playing {
            ("canvas.log", 1300)
        } else if has("--address-only") && !resume && !playing {
            ("address.log", 1400)
        } else if has("--motion-only") && !resume && !playing {
            ("motion.log", 1200)
        } else if has("--timer-only") {
            ("timer.log", 500)
        } else if has("--game-only") {
            ("game.log", 330)
        } else if six {
            ("six.log", if resume { 1050 } else { 1000 })
        } else if panes {
            ("panes.log", if resume { 325 } else { 320 })
        } else if has("--usage-only") {
            ("usage.log", 670)
        } else if has("--appearance-only") {
            ("appearance.log", 800)
        } else if !resume && has("--tabs-only") {
            ("tabs.log", 900)
        } else if !resume && has("--glass-only") {
            (
                if isolated {
                    "play-glass.log"
                } else {
                    "glass.log"
                },
                850,
            )
        } else if has("--finder-only") {
            ("finder.log", 620)
        } else if groups {
            ("groups.log", if resume { 590 } else { 540 })
        } else if has("--windows-only") {
            ("windows.log", 220)
        } else if has("--features-only") {
            ("features.log", 70)
        } else if playing {
            ("play.log", 40)
        } else if resume {
            ("reopen.log", 30)
        } else {
            ("desktop.log", 0)
        };
        let resume_path = resume.then_some(if panes {
            "/pane-4"
        } else if groups || six {
            "/pane-2"
        } else {
            "/another"
        });
        Self {
            log,
            phase,
            resume_path,
            addon,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restarts_keep_the_expected_origin_path_and_log() {
        for (arg, log, phase, path) in [
            ("--groups-only", "groups.log", 590, "/pane-2"),
            ("--panes-only", "panes.log", 325, "/pane-4"),
            ("--six-only", "six.log", 1050, "/pane-2"),
            ("--sable-probe", "reopen.log", 30, "/another"),
        ] {
            let run = Scenario::select(&[arg.into()], false, false, false, true);
            assert_eq!(
                (run.log, run.phase, run.resume_path),
                (log, phase, Some(path))
            );
        }
    }

    #[test]
    fn private_and_resumed_runs_never_start_the_download_probe() {
        for (private, resume) in [(true, false), (false, true), (true, true)] {
            let run = Scenario::select(&["--try-addon".into()], private, false, false, resume);
            assert!(!run.addon);
            assert_ne!(run.phase, 201);
        }
    }

    #[test]
    fn the_two_glass_windows_have_independent_logs() {
        for (isolated, expected) in [(true, "play-glass.log"), (false, "glass.log")] {
            let run = Scenario::select(&["--glass-only".into()], false, isolated, isolated, false);
            assert_eq!((run.log, run.phase), (expected, 850));
        }
    }
}

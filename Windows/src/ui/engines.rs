use super::*;
use crate::model::{sensitive, web};

impl App {
    pub(super) fn engine_menu_ui(&mut self, p: &mut Canvas, w: i32, h: i32) {
        match self.panel.clone() {
            Panel::Engines => {
                let current = self.current();
                let choice = current.engine_choice;
                let live = current.engine.unwrap_or_else(|| {
                    self.decision_for(current, &current.url, self.prefs.mode)
                        .engine
                });
                let site = host(&current.url);
                let status = if current.engine.is_some() {
                    "In use"
                } else {
                    "Next page"
                };
                let rule = self
                    .prefs
                    .rules
                    .get(&site)
                    .map(|e| e.label())
                    .unwrap_or("Default");
                p.text(
                    bx(16, 4, 190, 40),
                    "This tab only",
                    19,
                    true,
                    self.fg(),
                    false,
                );
                p.text(
                    bx(188, 5, w - 238, 38),
                    &format!("{status}  ·  {}", live.label()),
                    12,
                    true,
                    self.colors.accent,
                    true,
                );
                p.text(
                    bx(17, 44, w - 34, 22),
                    "Other tabs keep their engine, even on the same site.",
                    13,
                    false,
                    self.colors.muted,
                    false,
                );
                let off = self.prefs.mode == Mode::Lite;
                let note = if choice == Some(Engine::Servo) && live == Engine::Chromium {
                    "Startup failed. Select to retry."
                } else {
                    "Experimental. Some websites may not work."
                };
                let choices = [
                    (
                        "Use default",
                        "Follow your browser and website settings.",
                        None,
                    ),
                    (
                        "Chromium",
                        if off {
                            "Turn on Chromium in Browser defaults first."
                        } else {
                            "For sign-ins, extensions, games and video."
                        },
                        Some(Engine::Chromium),
                    ),
                    ("Servo", note, Some(Engine::Servo)),
                ];
                for (i, (label, desc, engine)) in choices.into_iter().enumerate() {
                    self.engine_row(
                        p,
                        bx(10, 76 + i as i32 * 57, w - 20, 53),
                        label,
                        desc,
                        Action::TabEngine(engine),
                        choice == engine,
                    );
                }
                p.fill(bx(16, 252, w - 32, 1), self.colors.border);
                if site.is_empty() {
                    p.text(
                        bx(19, 260, w - 36, 36),
                        "Open a page to set a website rule.",
                        13,
                        false,
                        self.colors.muted,
                        false,
                    );
                } else {
                    self.engine_more(
                        p,
                        bx(10, 258, w - 20, 38),
                        "Website rule",
                        rule,
                        Panel::SiteRules,
                    );
                }
                self.engine_more(
                    p,
                    bx(10, 297, w - 20, 38),
                    "Browser defaults",
                    self.prefs.mode.label(),
                    Panel::EngineDefaults,
                );
            }
            Panel::SiteRules | Panel::EngineDefaults => {
                let site = self.panel == Panel::SiteRules;
                self.icon_button(
                    p,
                    bx(9, 7, 32, 32),
                    "back",
                    Action::Show(Panel::Engines),
                    false,
                );
                p.text(
                    bx(47, 4, w - 100, 40),
                    if site {
                        "Website rule"
                    } else {
                        "Browser defaults"
                    },
                    18,
                    true,
                    self.fg(),
                    false,
                );
                let key = host(&self.current().url);
                let scope = if site {
                    format!("Host    ·    {key}")
                } else {
                    "These settings apply across all spaces.".into()
                };
                p.text(
                    bx(17, 45, w - 34, 22),
                    &scope,
                    13,
                    false,
                    self.colors.muted,
                    false,
                );
                if site {
                    let rule = self.prefs.rules.get(&key).copied();
                    for (i, (title, detail, engine)) in [
                        ("Reset site", "Use the browser default.", None),
                        (
                            "Chromium",
                            "Use Chromium on this host in Auto.",
                            Some(Engine::Chromium),
                        ),
                        (
                            "Servo",
                            "Use experimental Servo on this host in Auto.",
                            Some(Engine::Servo),
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        self.engine_row(
                            p,
                            bx(10, 75 + i as i32 * 61, w - 20, 56),
                            title,
                            detail,
                            Action::Site(engine),
                            rule == engine,
                        );
                    }
                    p.text(
                        bx(14, h - 37, w - 28, 23),
                        "A tab's own choice takes priority.",
                        13,
                        false,
                        self.colors.accent,
                        true,
                    );
                } else {
                    for (i, (title, detail, mode)) in [
                        (
                            "Auto",
                            "Chromium unless a tab or website says otherwise.",
                            Mode::Auto,
                        ),
                        (
                            "Chromium by default",
                            "Ignore website rules. Keep individual tab choices.",
                            Mode::Chromium,
                        ),
                        (
                            "Turn off Chromium",
                            "Switch every tab to experimental Servo.",
                            Mode::Lite,
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        self.engine_row(
                            p,
                            bx(10, 75 + i as i32 * 61, w - 20, 56),
                            title,
                            detail,
                            Action::Mode(mode),
                            self.prefs.mode == mode,
                        );
                    }
                    let status = if self.starting_label() {
                        "Chromium starting"
                    } else if self.renderer.chromium_pids.is_empty() {
                        "Chromium stopped"
                    } else if self.tabs.iter().any(|t| t.page.is_some()) {
                        "Chromium running"
                    } else {
                        "Closing Chromium…"
                    };
                    p.text(
                        bx(14, h - 37, w - 28, 23),
                        status,
                        13,
                        false,
                        self.colors.accent,
                        true,
                    );
                }
            }
            Panel::ConfirmTab(_, url, choice) => {
                let next = self.requested_engine(&url, choice).engine;
                let title = format!("Switch this tab to {}?", next.label());
                let detail = if self.current().opener.is_some() {
                    "Reloading disconnects this tab from its opening page."
                } else {
                    "Reloading can lose unsaved changes on this page."
                };
                self.popup_confirm(
                    p,
                    w,
                    [&title, &host(&url), detail, "Reload tab"],
                    Panel::Engines,
                );
                let info = if next == Engine::Servo {
                    "Sign-in stays in Chromium. Servo uses temporary storage."
                } else {
                    "Chromium uses its own sign-in and cookies."
                };
                p.text(bx(18, 105, w - 36, 20), info, 12, false, 0xffce92, false);
                let r = bx(17, 183, w - 34, 44);
                if web(&url) && !sensitive(&url) {
                    self.btn(p, r, "Try in a new tab instead", Action::TryEngine, 0);
                }
            }
            Panel::ConfirmSite(site, _) => self.popup_confirm(
                p,
                w,
                [
                    "Change this website rule?",
                    &site,
                    "Enables Auto. This tab may need to reload.",
                    "Apply rule",
                ],
                Panel::SiteRules,
            ),
            Panel::Confirm(mode) => {
                let (title, detail) = match mode {
                    Mode::Lite => (
                        "Turn off Chromium?",
                        "All Chromium tabs in all spaces will unload.",
                    ),
                    Mode::Chromium => (
                        "Change browser defaults?",
                        "Unpinned Servo tabs may need to reload.",
                    ),
                    Mode::Auto => ("Enable Auto?", "This tab may need to reload."),
                };
                self.popup_confirm(
                    p,
                    w,
                    [title, detail, "Save your work before switching.", "Switch"],
                    Panel::EngineDefaults,
                );
            }
            _ => {}
        }
    }
    fn engine_row(
        &mut self,
        p: &mut Canvas,
        r: Area,
        label: &str,
        detail: &str,
        action: Action,
        active: bool,
    ) {
        let hot = self.target(r, action);
        if active || hot {
            p.glass(
                r,
                11,
                if active {
                    self.colors.selected
                } else {
                    self.colors.hover
                },
            );
        }
        let ink = if active {
            self.colors.accent
        } else {
            self.colors.muted
        };
        p.arc((r.x + 19, r.cy()), 7, 0., 360., ink, 1.5);
        if active {
            p.circle((r.x + 19) as f32, r.cy() as f32, 3.6, self.colors.accent);
        }
        p.text(
            bx(r.x + 40, r.y + 5, r.w - 46, 22),
            label,
            15,
            true,
            if active {
                self.colors.accent
            } else {
                self.fg()
            },
            false,
        );
        p.text(
            bx(r.x + 40, r.y + 27, r.w - 46, 20),
            detail,
            12,
            false,
            self.colors.muted_or(0xabbdbb),
            false,
        );
    }
    fn engine_more(&mut self, p: &mut Canvas, r: Area, label: &str, status: &str, panel: Panel) {
        let hot = self.target(r, Action::Show(panel));
        if hot {
            p.glass(r, 9, self.colors.hover);
        }
        p.text(
            bx(r.x + 10, r.y, r.w - 144, r.h),
            label,
            14,
            false,
            self.fg(),
            false,
        );
        p.text(
            bx(r.x + r.w - 127, r.y, 94, r.h),
            status,
            12,
            true,
            self.colors.muted,
            true,
        );
        p.icon("forward", r.x + r.w - 17, r.cy(), self.colors.muted);
    }
    pub(super) fn popup_confirm(
        &mut self,
        p: &mut Canvas,
        w: i32,
        [title, subject, detail, accept]: [&str; 4],
        cancel: Panel,
    ) {
        p.text(bx(18, 9, w - 66, 37), title, 19, true, self.fg(), false);
        p.text(
            bx(18, 54, w - 36, 27),
            subject,
            14,
            true,
            self.colors.accent,
            false,
        );
        p.text(
            bx(18, 84, w - 36, 23),
            detail,
            13,
            false,
            self.colors.muted_or(0xbdcbc9),
            false,
        );
        self.btn(
            p,
            bx(17, 131, (w - 44) / 2, 39),
            "Cancel",
            Action::Show(cancel),
            0,
        );
        self.btn(
            p,
            bx((w + 8) / 2, 131, (w - 44) / 2, 39),
            accept,
            Action::Apply,
            1,
        );
    }
}

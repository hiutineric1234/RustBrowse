//! Editing a group, a space or a saved split uses the same name control.
use super::*;
impl App {
    pub(super) fn save_split_form(&mut self, p: &mut Canvas, w: i32) {
        let mixed = self
            .split_tree()
            .is_some_and(|t| t.contains(sable_core::split::Pane::Play));
        p.icon("split", 29, 26, self.colors.accent);
        p.text(
            bx(49, 5, w - 97, 40),
            "Save split",
            18,
            true,
            self.fg(),
            false,
        );
        if let Some(field) = self.name_field(w) {
            p.rounded(field, 10, self.field());
        }
        let details = if mixed {
            [
                "Save web tabs, sizes and a slot for Play.",
                "Opening uses the current or last Play window.",
            ]
        } else {
            [
                "Save these tabs, their positions and pane sizes.",
                "Open a copy later from Saved in any space.",
            ]
        };
        for (i, detail) in details.into_iter().enumerate() {
            p.text(
                bx(18, 106 + i as i32 * 24, w - 36, 24),
                detail,
                13,
                false,
                self.colors.muted,
                false,
            );
        }
        if let Some((note, _)) = &self.toast {
            p.text(
                bx(18, 153, w - 36, 24),
                note,
                13,
                true,
                self.colors.accent,
                false,
            );
        }
        self.btn(
            p,
            bx(16, 181, (w - 40) / 2, 39),
            "Cancel",
            Action::ExitPanel,
            0,
        );
        self.btn(
            p,
            bx((w + 8) / 2, 181, (w - 40) / 2, 39),
            "Save split",
            Action::SaveGroup,
            1,
        );
    }

    fn color_picker(&mut self, p: &mut Canvas) {
        for (i, ink) in COLORS.into_iter().enumerate() {
            let r = bx(13 + i as i32 * 46, 107, 42, 39);
            let hot = self.target(r, Action::Organize(O::Color(i as u8)));
            p.circle(r.mid() as f32, r.cy() as f32, 10., ink);
            if hot || self.pending_color as usize % COLORS.len() == i {
                p.arc(
                    (r.mid(), r.cy()),
                    14,
                    0.,
                    360.,
                    if hot { self.fg() } else { ink },
                    1.7,
                );
            }
        }
    }
    pub(super) fn group_form(&mut self, p: &mut Canvas, w: i32, name: Option<String>) {
        let editing = name.is_some();
        p.text(
            bx(19, 5, w - 68, 39),
            if editing { "Edit group" } else { "New group" },
            18,
            true,
            self.fg(),
            false,
        );
        if let Some(field) = self.name_field(w) {
            p.rounded(field, 10, self.field());
        }
        self.color_picker(p);
        let note = if editing {
            "Drag the group heading to move every tab together."
        } else {
            "Creates a blank tab. Drag other tabs onto the group."
        };
        let (label, ink) = self
            .toast
            .as_ref()
            .map_or((note, self.colors.muted), |(s, _)| (s.as_str(), PEACH));
        p.text(bx(19, 152, w - 38, 27), label, 13, false, ink, false);
        p.fill(bx(15, 185, w - 30, 1), self.colors.border);
        self.btn(
            p,
            bx(w - 167, 198, 150, 39),
            if editing {
                "Apply changes"
            } else {
                "Create group"
            },
            Action::Organize(O::CommitGroup),
            1,
        );
        if let Some(name) = name {
            self.btn(
                p,
                bx(17, 198, w - 195, 39),
                "New tab in group",
                Action::Organize(O::NewTabIn(name.clone())),
                0,
            );
            self.btn(
                p,
                bx(17, 249, w - 195, 36),
                "Save a copy",
                Action::SaveGroup,
                0,
            );
            self.btn(
                p,
                bx(w - 167, 249, 150, 36),
                "Ungroup",
                Action::Organize(O::Ungroup(name.clone())),
                0,
            );
            self.btn(
                p,
                bx(w - 167, 294, 150, 35),
                "Close group",
                Action::Show(Panel::CloseGroup(name)),
                3,
            );
            p.text(
                bx(19, 294, w - 195, 35),
                "Ungroup keeps every tab open.",
                13,
                false,
                self.colors.muted,
                false,
            );
        }
    }
    pub(super) fn space_form(&mut self, p: &mut Canvas, w: i32, id: Option<u32>) {
        self.icon_button(
            p,
            bx(8, 7, 34, 33),
            "back",
            Action::Show(Panel::Spaces),
            false,
        );
        p.text(
            bx(49, 5, w - 100, 39),
            if id.is_some() {
                "Edit space"
            } else {
                "New space"
            },
            18,
            true,
            self.fg(),
            false,
        );
        if let Some(field) = self.name_field(w) {
            p.rounded(field, 10, self.field());
        }
        self.color_picker(p);
        p.text(
            bx(19, 153, w - 38, 22),
            "Spaces share your regular Sable sign-in and bookmarks.",
            13,
            false,
            self.colors.muted,
            false,
        );
        p.fill(bx(15, 185, w - 30, 1), self.colors.border);
        if let Some(id) = id.filter(|_| self.spaces.len() > 1) {
            self.btn(
                p,
                bx(17, 202, 138, 39),
                "Remove space",
                Action::Show(Panel::RemoveSpace(id)),
                3,
            );
        }
        self.btn(
            p,
            bx(w - 169, 202, 152, 39),
            if id.is_some() {
                "Save changes"
            } else {
                "Create space"
            },
            Action::Organize(O::SaveSpace),
            1,
        );
    }
}

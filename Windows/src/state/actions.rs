//! All public commands pass through drag, private-window and Play policies before dispatch.
use super::*;

impl App {
    pub fn do_action(&mut self, a: Action) {
        if !matches!(a, Action::Suggest(_) | Action::Submit) {
            self.close_addresses();
        }
        if self.canvas.moving() && a == Action::ExitPanel && self.panel == Panel::Page {
            self.end_canvas_motion();
            return;
        }
        if self.canvas.resizing() || self.canvas.pressing_tab() {
            self.cancel_canvas_drag();
        }
        if a.requires_standalone_play() && !self.afk_available() {
            return;
        }
        if self.tab_drag.is_some() && !matches!(a, Action::ScrollRail(_)) {
            self.cancel_rail_drag();
            if a == Action::ExitPanel {
                return;
            }
        }
        if self.private && !a.in_private() {
            self.notice("This feature is available in a regular window.");
            self.refresh();
            return;
        }
        if a == Action::Incognito {
            if self.private {
                self.new_tab();
            } else if let Err(e) = private::launch() {
                self.notice(format!("Could not open Incognito. {e}"));
            }
            return;
        }
        if self.handle_play_action(&a) {
            return;
        }
        match a {
            Action::Incognito => unreachable!(),
            Action::DefaultBrowser => {
                self.set_panel(Panel::Page);
                match default_browser::open_settings(self.hwnd) {
                    Ok(()) => {
                        self.notice("Choose Sable Canvas for HTTP and HTTPS in Windows Settings.")
                    }
                    Err(error) => self.notice(error),
                }
            }
            Action::Sound(c) => self.sound(c),
            Action::VideoButton(ticket, c) => self.video_action(ticket, c),
            Action::EndPrivate => {
                if self.private {
                    unsafe {
                        let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
            }
            Action::GameWindow | Action::PlayLeft => self.start_game(a == Action::PlayLeft),
            Action::PopOut | Action::FocusDock => {}
            Action::PinProfiles => {
                if self.player.is_some() && self.panel == Panel::Profiles {
                    self.profiles_pinned = !self.profiles_pinned;
                    if let Some(p) = &self.popup {
                        p.refresh();
                    }
                }
            }
            Action::AskClosePlay(pid) => self.ask_to_close_play(pid),
            Action::Play => self.enter_play(false),
            Action::AfkKey => {
                if self.player.is_some() {
                    self.set_profile(if self.resting() {
                        Profile::Focus
                    } else {
                        Profile::Afk
                    });
                }
            }
            Action::SetProfile(profile) => self.set_profile(profile),
            Action::Timer(command) => self.timer_command(command),
            Action::AfkSound
            | Action::AfkTrigger
            | Action::AutoFull
            | Action::KeepScreenOn
            | Action::GameCpu => {
                if a == Action::GameCpu && self.game_job.is_none() {
                    self.notice("Windows CPU control is unavailable for this window.");
                    self.refresh();
                    return;
                }
                if let Some(p) = self.player.as_mut() {
                    match a.change_play_option(p, &self.base) {
                        Ok(()) if self.isolated => self.notify_options_changed(),
                        Err(e) => self.notice(e),
                        _ => {}
                    }
                    self.layout();
                }
            }
            Action::Import => self.set_panel(Panel::Import),
            Action::FindSources if self.panel == Panel::Import => {
                self.imports.sources = transfer::local::find(&self.imports.source_root);
                self.set_panel(Panel::Sources);
            }
            Action::UseSource(i) if self.panel == Panel::Sources => {
                if let Some(source) = self.imports.sources.get(i).cloned() {
                    self.begin_review(transfer::Input::Browser(source));
                }
            }
            Action::Guide | Action::TransferFolder if self.panel == Panel::Import => {
                if let Err(e) = transfer::open_help(a == Action::Guide) {
                    self.notice(e);
                }
            }
            Action::Guide | Action::TransferFolder | Action::FindSources | Action::UseSource(_) => {
            }
            Action::Archive(filter) => self.open_archive(filter),
            Action::ChooseFile => self.choose_import_file(),
            Action::ImportKind(i) => self.toggle_import_kind(i),
            Action::ImportSync => self.toggle_import_sync(),
            Action::Dismiss => self.dismiss_notice(),
            Action::Configure(section) => {
                self.set_panel(Panel::Page);
                if let Err(e) = self.show_settings(section) {
                    self.notice(e);
                }
            }
            Action::TogglePeek => {
                self.prefs.hover_tabs = !self.prefs.hover_tabs;
                self.peek_rail = false;
                self.layout();
                self.save_prefs();
            }
            Action::ToggleWindual
            | Action::BrowseKeys(_)
            | Action::Bind(_)
            | Action::DefaultKey(_)
            | Action::Captured(_) => {}
            Action::Pin(tool) => {
                if self.panel.tool_menu() {
                    self.toggle_pin(tool);
                }
            }
            Action::OpenExtensionLink(url) => self.open_extension_link(url),
            Action::OpenExtension(id) => self.open_extension(id),
            Action::Bitwarden => self.toggle_bitwarden(),
            Action::ChooseExtension => self.choose_extension(),
            Action::ChangeExt(id) => self.change_extension(id),
            Action::New => self.new_tab(),
            Action::ToggleRail if self.on_canvas() => self.set_canvas(false),
            Action::ToggleRail => {
                if self.w < 820 && self.prefs.compact_tabs {
                    self.notice("Widen the window to expand the tab list.");
                }
                self.prefs.compact_tabs = !self.prefs.compact_tabs;
                self.save_prefs();
                self.layout();
            }
            Action::ScrollRail(delta) => {
                self.manual_scroll = true;
                self.first = self
                    .first
                    .saturating_add_signed(delta as isize)
                    .min(self.rail().rows.len().saturating_sub(self.rail_slots()));
            }
            Action::RevealTab => {
                self.manual_scroll = false;
                self.hover = None;
            }
            Action::SetSearch(engine) => {
                self.prefs.search = engine;
                self.save_prefs();
                self.set_panel(Panel::Page);
                self.notice(format!("Search with {}", engine.label()));
            }
            Action::EditSite(index) => self.set_panel(Panel::SiteAddress(index)),
            Action::MoveSite(index, by) => self.move_site(index, by),
            Action::SitePage(direction) => {
                self.site_page = self.site_page.saturating_add_signed(direction as isize);
            }
            Action::Submit if self.panel.site_form() => self.save_site_form(),
            Action::Organize(op) => self.organize(op),
            Action::Find(cmd) => self.find_tabs(cmd),
            Action::Suggest(cmd) => self.address_command(cmd),
            Action::Split(cmd) => self.split_command(cmd),
            Action::Stack(cmd) => self.stack_command(cmd),
            Action::NewGroup => self.create_group(),
            Action::SaveGroup if self.panel == Panel::SaveSplit => self.save_split(),
            Action::SaveGroup
                if self.split_tree().is_some()
                    && matches!(self.panel, Panel::Page | Panel::Split) =>
            {
                self.set_panel(Panel::SaveSplit)
            }
            Action::SaveGroup => self.save_group(),
            Action::MoveGroup(group) => {
                if group == session::DEFAULT || self.groups().contains(&group) {
                    self.move_group(group);
                }
            }
            Action::OpenGroup(i) => self.open_saved_group(i),
            Action::Select(id) => {
                if let Some(i) = self.rail_index(id) {
                    self.select(i);
                }
            }
            Action::Close(id) => {
                if let Some(i) = self.rail_index(id) {
                    self.user_close_tab(i);
                }
            }
            Action::CloseCurrent => self.user_close_tab(self.sel),
            Action::Reopen => self.reopen_closed(),
            Action::Cycle(forward) => self.cycle_tab(forward),
            Action::JumpTab(slot) => self.jump_to_tab(slot),
            Action::CyclePane(forward) => {
                self.cycle_pane(split::Pane::Tab(self.current().id), forward)
            }
            Action::Go(url) => {
                if matches!(self.panel, Panel::Library(_) | Panel::Archive) && !self.home() {
                    self.new_tab();
                }
                self.load(url);
            }
            Action::Focus | Action::PlaceEdit(_) => {
                self.place_edit(a);
                self.address_change(suggest::Change::Open);
            }
            Action::Submit if self.panel == Panel::Archive => {
                self.find_imported(self.imports.archive.filter)
            }
            Action::Submit => {
                if self.submit_suggestion() {
                    return;
                }
                let Some(input) = edit::submitted_text(self.edit) else {
                    return;
                };
                match self.prefs.search.address(&input) {
                    Ok(link) => self.load(link),
                    Err(e) => self.notice(e),
                }
            }
            Action::Home => {
                if !self.home() {
                    self.new_tab();
                } else {
                    self.set_panel(Panel::Page);
                    self.focus_edit();
                }
            }
            Action::Back => {
                if self.stack_history(false) {
                    return;
                }
                if let Some(p) = &self.current().page {
                    if self.isolated && self.sel != 0 && !p.can_go_back() {
                        self.close_tab(self.sel);
                    } else {
                        p.back();
                    }
                }
            }
            Action::Forward => {
                if self.stack_history(true) {
                    return;
                }
                if let Some(p) = &self.current().page {
                    p.forward();
                }
            }
            Action::Reload => {
                if let Some(p) = &self.current().page {
                    p.reload();
                } else if !self.home() {
                    self.load(self.current().url.clone());
                }
            }
            Action::ToggleOled => {
                self.prefs.oled = !self.prefs.oled;
                self.apply_theme();
                self.layout();
                self.save_prefs();
                if self.in_servo() {
                    self.notice("Servo pages use the new theme on their next launch.");
                }
            }
            Action::SetTabFont(style) => {
                self.prefs.tab_font = style;
                self.save_prefs();
                self.refresh();
            }
            Action::ToggleTextSize | Action::ToggleToolNames => {
                if a == Action::ToggleTextSize {
                    self.prefs.large_text = !self.prefs.large_text;
                } else {
                    self.prefs.tool_names = !self.prefs.tool_names;
                }
                self.save_prefs();
                if !self.isolated && !self.private {
                    self.notify_options_changed();
                }
                self.layout();
            }
            Action::ToggleSaver => {
                self.prefs.saver = !self.prefs.saver;
                self.layout();
                self.save_prefs();
            }
            Action::TryEngine => self.try_engine(),
            Action::Mode(mode) => self.request_mode(mode),
            Action::TabEngine(engine) => self.choose_tab_engine(engine, false),
            Action::Site(engine) => {
                if !self.home() {
                    self.set_panel(Panel::ConfirmSite(host(&self.current().url), engine));
                }
            }
            Action::Show(panel) => {
                if self.panel == panel {
                    self.set_panel(Panel::Page)
                } else {
                    self.set_panel(panel);
                }
            }
            Action::ExitPanel => self.close_panel(),
            Action::Bookmark => self.add("bookmark"),
            Action::Send => self.add("tab"),
            Action::Sync => self.start_pairing(),
            Action::Full | Action::Borderless => self.toggle_window_mode(a == Action::Borderless),
            #[cfg(debug_assertions)]
            Action::CloseApp => unsafe {
                let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            },
            Action::Scroll(change) => self.scroll_panel(change),
            Action::Unload => self.set_panel(Panel::Discard),
            Action::Apply => self.confirm_panel(),
        }
        self.refresh();
    }
}

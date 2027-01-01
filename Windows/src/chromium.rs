//! WebView2 lives on the UI apartment. Completion handlers enqueue results instead
//! of calling into the window state while it might still be processing a command.
use crate::{
    model,
    runtime::{post, shortcut},
    tools::ExtensionAction,
    Event,
};
use std::path::Path;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{Interface, Result as WinResult, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::Foundation::{HWND, RECT},
};

mod extensions;
mod icon;
#[cfg(debug_assertions)]
mod probe;
mod vault;

pub use extensions::{choose_extension, Extension};
pub use vault::Vault;
pub(crate) mod usage;
pub type Environment = ICoreWebView2Environment;
pub fn start(hwnd: HWND, dir: &Path, epoch: u64, extensions: bool) -> WinResult<()> {
    let profile = HSTRING::from(dir.as_os_str());
    let ready =
        CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, env| {
            let value = result
                .map_err(|e| e.to_string())
                .and_then(|_| env.ok_or("WebView2 is unavailable.".to_string()));
            post(hwnd, Event::Environment(epoch, value));
            Ok(())
        }));
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_are_browser_extensions_enabled(extensions);
    }
    let interface: ICoreWebView2EnvironmentOptions = options.into();
    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &profile, &interface, &ready)
    }
}

pub fn observe(hwnd: HWND, env: &Environment) -> WinResult<()> {
    let source = env.cast::<ICoreWebView2Environment5>()?;
    let exit = BrowserProcessExitedEventHandler::create(Box::new(move |_, args| {
        let mut pid = 0;
        if let Some(a) = args {
            unsafe { a.BrowserProcessId(&mut pid)? };
        }
        post(hwnd, Event::Exited(pid));
        Ok(())
    }));
    unsafe { source.add_BrowserProcessExited(&exit, &mut 0) }
}
pub fn create(
    env: &Environment,
    hwnd: HWND,
    ticket: u64,
    private: bool,
    canvas_capable: bool,
) -> WinResult<()> {
    // On supported runtimes the host gets the original mouse event before
    // WebView2. A clipped preview can then be selected without following a link.
    // Never fall back to a regular profile for an InPrivate request.
    let configured = if private || canvas_capable {
        let setup = env.cast::<ICoreWebView2Environment10>().and_then(|api| {
            let options = unsafe { api.CreateCoreWebView2ControllerOptions()? };
            Ok((api, options))
        });
        match setup {
            Ok((api, options)) => {
                if private {
                    unsafe {
                        options.SetProfileName(windows::core::w!("Incognito"))?;
                        options.SetIsInPrivateModeEnabled(true)?;
                    }
                }
                let routed = canvas_capable
                    && options
                        .cast::<ICoreWebView2ControllerOptions4>()
                        .and_then(|o| unsafe { o.SetAllowHostInputProcessing(true) })
                        .is_ok();
                (private || routed).then_some((api, options, routed))
            }
            Err(e) if private => return Err(e),
            Err(_) => None,
        }
    } else {
        None
    };
    let host_input = configured.as_ref().is_some_and(|(_, _, on)| *on);
    let ready = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |result, controller| {
            let value = result
                .map_err(|e| e.to_string())
                .and_then(|_| controller.ok_or("No Chromium controller".into()))
                .and_then(|c| {
                    unsafe { Page::new(hwnd, ticket, c, private, host_input) }
                        .map_err(|e| e.to_string())
                });
            match value {
                Ok(page) => page.prepare_audio(hwnd, ticket),
                Err(error) => post(hwnd, Event::Created(ticket, Err(error))),
            }
            Ok(())
        },
    ));
    unsafe {
        if let Some((api, options, _)) = configured {
            api.CreateCoreWebView2ControllerWithOptions(hwnd, &options, &ready)
        } else {
            env.CreateCoreWebView2Controller(hwnd, &ready)
        }
    }
}
struct Control(ICoreWebView2Controller);
impl Drop for Control {
    fn drop(&mut self) {
        unsafe {
            let _ = self.0.Close();
        }
    }
}
/// Owns a WebView2 popup deferral on the UI apartment. Complete on all
/// outcomes, including a closed or superseded opener and app shutdown.
pub struct WindowRequest {
    args: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: Option<ICoreWebView2Deferral>,
}
impl WindowRequest {
    unsafe fn new(args: ICoreWebView2NewWindowRequestedEventArgs) -> WinResult<Self> {
        let deferral = Some(args.GetDeferral()?);
        Ok(Self { args, deferral })
    }

    /// The runtime must perform the initial navigation itself. Replaying
    /// the URI here would discard form bodies and the opener relationship.
    pub fn attach(mut self, page: &Page) -> WinResult<()> {
        unsafe {
            self.args.SetNewWindow(&page.core)?;
            self.complete()
        }
    }
    fn complete(&mut self) -> WinResult<()> {
        if let Some(token) = self.deferral.take() {
            unsafe {
                token.Complete()?;
            }
        }
        Ok(())
    }
}
impl Drop for WindowRequest {
    fn drop(&mut self) {
        let _ = self.complete();
    }
}

pub struct Page {
    ctl: Control,
    core: ICoreWebView2,
    pub pid: u32,
    pub visible: bool,
    pub suspended: bool,
    pub pending: bool,
    native_focus: std::rc::Rc<std::cell::Cell<bool>>,
    owner: HWND,
    ticket: u64,
    pub(crate) host_input: bool,
    last_bounds: Option<RECT>,
    profile_mute: bool,
    tab_mute: bool,
    pub icon: icon::IconSlot,
}
unsafe fn string(get: impl FnOnce(*mut PWSTR) -> WinResult<()>) -> WinResult<String> {
    let mut p = PWSTR::null();
    get(&mut p)?;
    Ok(CoTaskMemPWSTR::from(p).to_string())
}
impl Page {
    unsafe fn new(
        hwnd: HWND,
        id: u64,
        c: ICoreWebView2Controller,
        private: bool,
        host_input: bool,
    ) -> WinResult<Self> {
        let ctl = Control(c);
        ctl.0.SetIsVisible(false)?;
        let core = ctl.0.CoreWebView2()?;
        if private {
            let mut confirmed = BOOL::default();
            core.cast::<ICoreWebView2_13>()?
                .Profile()?
                .IsInPrivateModeEnabled(&mut confirmed)?;
            if !confirmed.as_bool() {
                return Err(windows::core::Error::new(
                    windows::Win32::Foundation::E_FAIL,
                    "WebView2 could not confirm InPrivate mode. Navigation blocked.",
                ));
            }
        }
        let mut pid = 0;
        core.BrowserProcessId(&mut pid)?;
        let settings = core.Settings()?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsWebMessageEnabled(false)?;
        if let Ok(s) = settings.cast::<ICoreWebView2Settings4>() {
            let _ = s.SetIsPasswordAutosaveEnabled(false);
            let _ = s.SetIsGeneralAutofillEnabled(false);
        }
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let url = string(|p| a.Uri(p))?;
                    if !model::navigable(&url) && url != "about:blank" {
                        a.SetCancel(true)?;
                        return Ok(());
                    }
                    let mut navigation = 0;
                    a.NavigationId(&mut navigation)?;
                    let mut user = BOOL::default();
                    let _ = a.IsUserInitiated(&mut user);
                    post(
                        hwnd,
                        Event::Loading(
                            id,
                            navigation,
                            user.as_bool(),
                            crate::state::suggest::eligible(&url),
                        ),
                    );
                }
                Ok(())
            })),
            &mut 0,
        )?;
        core.add_ContentLoading(
            &ContentLoadingEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut navigation = 0;
                    a.NavigationId(&mut navigation)?;
                    post(hwnd, Event::NewDocument(id, navigation));
                }
                Ok(())
            })),
            &mut 0,
        )?;
        core.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(web) = sender {
                    let url = string(|p| web.Source(p))?;
                    if model::navigable(&url) || url == "about:blank" {
                        post(hwnd, Event::Location(id, url));
                    }
                }
                Ok(())
            })),
            &mut 0,
        )?;
        core.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(web) = sender {
                    post(hwnd, Event::Title(id, string(|p| web.DocumentTitle(p))?));
                }
                Ok(())
            })),
            &mut 0,
        )?;
        core.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut ok = BOOL::default();
                    a.IsSuccess(&mut ok)?;
                    let mut navigation = 0;
                    a.NavigationId(&mut navigation)?;
                    post(hwnd, Event::Loaded(id, navigation, ok.as_bool()));
                }
                Ok(())
            })),
            &mut 0,
        )?;
        core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    a.SetHandled(true)?;
                    let mut user = BOOL::default();
                    a.IsUserInitiated(&mut user)?;
                    let url = string(|p| a.Uri(p))?;
                    if user.as_bool()
                        && (model::navigable(&url) || url.is_empty() || url == "about:blank")
                    {
                        post(hwnd, Event::NewWindow(id, WindowRequest::new(a)?));
                    }
                }
                Ok(())
            })),
            &mut 0,
        )?;
        core.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                post(hwnd, Event::WindowClosed(id));
                Ok(())
            })),
            &mut 0,
        )?;
        core.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                if let Some(web) = sender {
                    let mut full = BOOL::default();
                    web.ContainsFullScreenElement(&mut full)?;
                    post(hwnd, Event::Video(id, full.as_bool()));
                }
                Ok(())
            })),
            &mut 0,
        )?;
        if host_input {
            if let Ok(audio) = core.cast::<ICoreWebView2_8>() {
                let _ = audio.add_IsDocumentPlayingAudioChanged(
                    &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(
                        move |sender, _| {
                            if let Some(web) = sender {
                                let mut playing = BOOL::default();
                                web.cast::<ICoreWebView2_8>()?
                                    .IsDocumentPlayingAudio(&mut playing)?;
                                if playing.as_bool() {
                                    post(hwnd, Event::AudioStarted(id));
                                }
                            }
                            Ok(())
                        },
                    )),
                    &mut 0,
                );
            }
        }
        core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut why = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    a.ProcessFailedKind(&mut why)?;
                    if why == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                        || why == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                    {
                        post(hwnd, Event::Failed(id));
                    } else if why == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE {
                        post(hwnd, Event::Unresponsive(id));
                    }
                }
                Ok(())
            })),
            &mut 0,
        )?;
        // A controller may already have lost focus by the time its earlier
        // GotFocus reaches the application queue. Keep this on the same STA.
        let native_focus = std::rc::Rc::new(std::cell::Cell::new(false));
        let gained = native_focus.clone();
        let lost = native_focus.clone();
        ctl.0.add_LostFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                lost.set(false);
                Ok(())
            })),
            &mut 0,
        )?;
        ctl.0.add_GotFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
                gained.set(true);
                post(hwnd, Event::PageFocus(id));
                Ok(())
            })),
            &mut 0,
        )?;
        ctl.0.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                    a.KeyEventKind(&mut kind)?;
                    if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                        || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                    {
                        let mut key = 0;
                        a.VirtualKey(&mut key)?;
                        if let Some(action) = shortcut(key) {
                            a.SetHandled(true)?;
                            post(hwnd, Event::Action(action));
                        }
                    }
                }
                Ok(())
            })),
            &mut 0,
        )?;
        Ok(Self {
            ctl,
            core,
            pid,
            visible: false,
            suspended: false,
            pending: false,
            profile_mute: false,
            native_focus,
            owner: hwnd,
            ticket: id,
            host_input,
            last_bounds: None,
            tab_mute: false,
            icon: Default::default(),
        })
    }
    /// Wait for registration before the first navigation. This is a best-
    /// effort capability, not a prerequisite for loading a website. The
    /// extension popup has its own controller and does not run this code.
    fn prepare_audio(self, hwnd: HWND, ticket: u64) {
        use std::{cell::Cell, rc::Rc};
        let core = self.core.clone();
        let pending = Rc::new(Cell::new(Some(self)));
        let ready = {
            let waiting = pending.clone();
            AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, _| {
                if let Some(page) = waiting.take() {
                    post(hwnd, Event::Created(ticket, Ok(page)));
                }
                Ok(())
            }))
        };
        if unsafe {
            core.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(include_str!("../assets/audio/output.js")),
                &ready,
            )
        }
        .is_err()
        {
            if let Some(page) = pending.take() {
                post(hwnd, Event::Created(ticket, Ok(page)));
            }
        }
    }
    pub fn volume(&self, hwnd: HWND, ticket: u64, id: u64, level: u16) -> WinResult<()> {
        let script = include_str!("../assets/audio/volume.js")
            .replace("__SABLE_GAIN__", &level.min(crate::music::MAX).to_string());
        let done = ExecuteScriptCompletedHandler::create(Box::new(move |ok, raw| {
            let result = if ok.is_ok() {
                raw.parse::<i32>().unwrap_or(-1)
            } else {
                -1
            };
            post(hwnd, Event::Volume(ticket, id, result));
            Ok(())
        }));
        unsafe { self.core.ExecuteScript(&HSTRING::from(script), &done) }
    }
    pub(crate) fn detect_video(&self, generation: u64) {
        let (hwnd, ticket) = (self.owner, self.ticket);
        let script =
            include_str!("../assets/audio/video.js").replace("__SABLE_VIDEO_ACTION__", "0");
        let done = ExecuteScriptCompletedHandler::create(Box::new(move |ok, result| {
            if ok.is_ok() && result == "true" {
                post(hwnd, Event::DetectedVideo(ticket, generation));
            }
            Ok(())
        }));
        unsafe {
            let _ = self.core.ExecuteScript(&HSTRING::from(script), &done);
        }
    }
    pub(crate) fn video_action(&self, hwnd: HWND, ticket: u64, command: u8) -> WinResult<()> {
        let script = include_str!("../assets/audio/video.js")
            .replace("__SABLE_VIDEO_ACTION__", &command.to_string());
        let done = ExecuteScriptCompletedHandler::create(Box::new(move |ok, raw| {
            let result = if ok.is_ok() {
                raw.parse::<i32>().unwrap_or(-2)
            } else {
                -2
            };
            post(hwnd, Event::VideoFeedback(ticket, result));
            Ok(())
        }));
        unsafe { self.core.ExecuteScript(&HSTRING::from(script), &done) }
    }
    pub fn appearance(&self, oled: bool) {
        unsafe {
            if let Ok(ctl) = self.ctl.0.cast::<ICoreWebView2Controller2>() {
                let level = if oled { 0 } else { 25 };
                let _ = ctl.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                    A: 255,
                    R: level,
                    G: level,
                    B: level,
                });
            }
            if let Ok(profile) = self
                .core
                .cast::<ICoreWebView2_13>()
                .and_then(|c| c.Profile())
            {
                let _ = profile.SetPreferredColorScheme(if oled {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
                } else {
                    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO
                });
            }
        }
    }
    pub fn open(&self, url: &str) -> WinResult<()> {
        unsafe { self.core.Navigate(&HSTRING::from(url)) }
    }
    pub(crate) fn owns_focus(&self) -> bool {
        // Several newly revealed WebViews can report GotFocus together.
        // Only the one containing the focused input HWND owns the keyboard.
        use windows::Win32::{
            Foundation::POINT,
            Graphics::Gdi::ScreenToClient,
            UI::{
                Input::KeyboardAndMouse::GetFocus,
                WindowsAndMessaging::{GetWindowRect, IsChild},
            },
        };
        if !self.native_focus.get() || !self.visible {
            return false;
        }
        if !self.host_input {
            return true;
        }
        unsafe {
            let focused = GetFocus();
            let mut rect = RECT::default();
            let mut view = RECT::default();
            if !IsChild(self.owner, focused).as_bool()
                || GetWindowRect(focused, &mut rect).is_err()
                || self.ctl.0.Bounds(&mut view).is_err()
            {
                return false;
            }
            let mut p = POINT {
                x: (rect.left + rect.right) / 2,
                y: (rect.top + rect.bottom) / 2,
            };
            ScreenToClient(self.owner, &mut p).as_bool()
                && (view.left..view.right).contains(&p.x)
                && (view.top..view.bottom).contains(&p.y)
        }
    }
    pub fn focus(&self) {
        unsafe {
            let had_event = self.host_input && self.native_focus.get() && !self.owns_focus();
            if self
                .ctl
                .0
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
                .is_ok()
                && had_event
            {
                // Input-enabled controllers can already have reported
                // GotFocus when shown. Verify the actual HWND after dispatch.
                post(self.owner, Event::PageFocus(self.ticket));
            }
        }
    }
    pub fn can_go_back(&self) -> bool {
        let mut back = BOOL::default();
        unsafe { self.core.CanGoBack(&mut back).is_ok() && back.as_bool() }
    }
    pub fn can_go_forward(&self) -> bool {
        let mut forward = BOOL::default();
        unsafe { self.core.CanGoForward(&mut forward).is_ok() && forward.as_bool() }
    }
    pub fn back(&self) {
        unsafe {
            let _ = self.core.GoBack();
        }
    }
    pub fn forward(&self) {
        unsafe {
            let _ = self.core.GoForward();
        }
    }
    pub fn reload(&self) {
        unsafe {
            let _ = self.core.Reload();
        }
    }
    pub fn busy_audio(&self) -> bool {
        let mut audio = BOOL::default();
        unsafe {
            self.core
                .cast::<ICoreWebView2_8>()
                .and_then(|c| c.IsDocumentPlayingAudio(&mut audio))
        }
        .is_err()
            || audio.as_bool()
    }
    pub fn mute(&mut self, on: bool) -> bool {
        if !self.set_mute(on || self.tab_mute) {
            return false;
        }
        self.profile_mute = on;
        true
    }
    pub fn mute_tab(&mut self, on: bool) -> bool {
        if !self.set_mute(self.profile_mute || on) {
            return false;
        }
        self.tab_mute = on;
        true
    }
    fn set_mute(&self, on: bool) -> bool {
        if (self.profile_mute || self.tab_mute) == on {
            return true;
        }
        unsafe {
            self.core
                .cast::<ICoreWebView2_8>()
                .and_then(|w| w.SetIsMuted(on))
        }
        .is_ok()
    }
    pub fn resume(&mut self) {
        // A hidden page can become visible before TrySuspend completes.
        // Its callback still owns pending. Retry on failure at the next
        // layout instead of reporting a sleeping renderer as awake.
        if self.suspended || self.pending {
            if let Ok(c) = self.core.cast::<ICoreWebView2_3>() {
                if unsafe { c.Resume() }.is_ok() {
                    self.suspended = false;
                }
            }
        }
    }
    pub fn parent_moved(&self) {
        if self.visible {
            unsafe {
                let _ = self.ctl.0.NotifyParentWindowPositionChanged();
            }
        }
    }
    // Re-selecting the current pane is a non-destructive input recovery
    // path. Preserve the document, its history, form contents and media.
    pub(crate) fn recheck_input(&mut self) {
        unsafe {
            let mut flag = BOOL::default();
            if self.ctl.0.IsVisible(&mut flag).is_ok() {
                self.visible = flag.as_bool();
            }
            if let Ok(api) = self.core.cast::<ICoreWebView2_3>() {
                if api.IsSuspended(&mut flag).is_ok() {
                    self.suspended = flag.as_bool();
                }
            }
        }
        self.resume();
        self.parent_moved();
    }
    pub(crate) fn move_card(&mut self, bounds: RECT) {
        // An inner divider changes only two views. Avoid redundant COM
        // calls to the preview controllers and repeated rounded drag frames.
        if self.last_bounds != Some(bounds) && unsafe { self.ctl.0.SetBounds(bounds) }.is_ok() {
            self.last_bounds = Some(bounds);
        }
    }
    pub fn position(&mut self, bounds: RECT, show: bool, saver: bool) {
        unsafe {
            if show {
                self.last_bounds = self.ctl.0.SetBounds(bounds).ok().map(|_| bounds);
                self.resume();
            }
            if show != self.visible && self.ctl.0.SetIsVisible(show).is_ok() {
                self.visible = show;
                self.parent_moved();
            }
            if !self.suspended {
                if let Ok(c) = self.core.cast::<ICoreWebView2_19>() {
                    let _ = c.SetMemoryUsageTargetLevel(if show || !saver {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                    } else {
                        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                    });
                }
            }
        }
    }
    pub fn suspend(&mut self, hwnd: HWND, id: u64, force: bool) -> bool {
        if self.suspended || self.pending {
            return true;
        }
        if self.visible || (!force && self.busy_audio()) {
            return false;
        }
        unsafe {
            let Ok(c) = self.core.cast::<ICoreWebView2_3>() else {
                return false;
            };
            let done = TrySuspendCompletedHandler::create(Box::new(move |result, ok| {
                post(hwnd, Event::Suspended(id, result.is_ok() && ok));
                Ok(())
            }));
            if let Ok(t) = self.core.cast::<ICoreWebView2_19>() {
                let _ = t.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
            }
            self.pending = c.TrySuspend(&done).is_ok();
            self.pending
        }
    }
}

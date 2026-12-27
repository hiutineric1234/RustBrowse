//! WebView2 lives on the UI apartment. Completion handlers enqueue results instead
//! of calling into the window state while it might still be processing a command.
use crate::{model, post, shortcut, tools::ExtensionAction, Event};
use std::path::Path;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{Interface, Result as WinResult, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::Foundation::{HWND, RECT},
};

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
pub fn create(env: &Environment, hwnd: HWND, ticket: u64, private: bool) -> WinResult<()> {
    let ready = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
        move |result, controller| {
            let value = result
                .map_err(|e| e.to_string())
                .and_then(|_| controller.ok_or("No Chromium controller".into()))
                .and_then(|c| {
                    unsafe { Page::new(hwnd, ticket, c, private) }.map_err(|e| e.to_string())
                });
            post(hwnd, Event::Created(ticket, value));
            Ok(())
        },
    ));
    unsafe {
        if private {
            let env = env.cast::<ICoreWebView2Environment10>()?;
            let options = env.CreateCoreWebView2ControllerOptions()?;
            options.SetProfileName(windows::core::w!("Incognito"))?;
            options.SetIsInPrivateModeEnabled(true)?;
            env.CreateCoreWebView2ControllerWithOptions(hwnd, &options, &ready)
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
    pub muted: bool,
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
                    post(hwnd, Event::Loading(id, navigation));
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
        core.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut why = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                    a.ProcessFailedKind(&mut why)?;
                    if why == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                        || why == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                    {
                        post(hwnd, Event::Failed(id));
                    }
                }
                Ok(())
            })),
            &mut 0,
        )?;
        ctl.0.add_GotFocus(
            &FocusChangedEventHandler::create(Box::new(move |_, _| {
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
            muted: false,
        })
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
    pub fn focus(&self) {
        unsafe {
            let _ = self
                .ctl
                .0
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }
    pub fn can_go_back(&self) -> bool {
        let mut back = BOOL::default();
        unsafe { self.core.CanGoBack(&mut back).is_ok() && back.as_bool() }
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
        if self.muted == on {
            return true;
        }
        if unsafe {
            self.core
                .cast::<ICoreWebView2_8>()
                .and_then(|w| w.SetIsMuted(on))
        }
        .is_ok()
        {
            self.muted = on;
            true
        } else {
            false
        }
    }
    pub fn resume(&mut self) {
        if self.suspended {
            if let Ok(c) = self.core.cast::<ICoreWebView2_3>() {
                unsafe {
                    let _ = c.Resume();
                }
            }
            self.suspended = false;
        }
    }
    pub fn position(&mut self, bounds: RECT, show: bool, saver: bool) {
        unsafe {
            if show {
                let _ = self.ctl.0.SetBounds(bounds);
                self.resume();
            }
            if show != self.visible {
                let _ = self.ctl.0.SetIsVisible(show);
                self.visible = show;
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

pub struct Extension {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    entry: ICoreWebView2BrowserExtension,
}
fn changed(hwnd: HWND, result: WinResult<()>) -> WinResult<()> {
    post(hwnd, Event::Updated(result.map_err(|e| e.to_string())));
    Ok(())
}
impl Extension {
    pub fn change(&self, hwnd: HWND, remove: bool) -> WinResult<()> {
        unsafe {
            if remove {
                self.entry
                    .Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(
                        move |r| changed(hwnd, r),
                    )))
            } else {
                self.entry.Enable(
                    !self.enabled,
                    &BrowserExtensionEnableCompletedHandler::create(Box::new(move |r| {
                        changed(hwnd, r)
                    })),
                )
            }
        }
    }
}
impl Page {
    fn profile(&self) -> WinResult<ICoreWebView2Profile7> {
        unsafe { self.core.cast::<ICoreWebView2_13>()?.Profile()?.cast() }
    }
    pub fn extensions(&self, hwnd: HWND, request: u64) -> WinResult<()> {
        unsafe {
            self.profile()?.GetBrowserExtensions(
                &ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(
                    move |status, list| {
                        let collect = || -> WinResult<Vec<Extension>> {
                            status?;
                            let list = list.ok_or_else(|| {
                                windows::core::Error::from(windows::Win32::Foundation::E_FAIL)
                            })?;
                            let mut count = 0;
                            list.Count(&mut count)?;
                            let mut rows = vec![];
                            for i in 0..count {
                                let entry = list.GetValueAtIndex(i)?;
                                let id = string(|p| entry.Id(p))?;
                                if matches!(
                                    id.as_str(),
                                    "dgiklkfkllikcanfonkcabmbdfmgleag"
                                        | "mhjfbmdgcfjbbpaeojofohoefgiehjai"
                                ) {
                                    continue;
                                }
                                let name = string(|p| entry.Name(p))?;
                                let mut enabled = BOOL::default();
                                entry.IsEnabled(&mut enabled)?;
                                rows.push(Extension {
                                    id,
                                    name,
                                    enabled: enabled.as_bool(),
                                    entry,
                                });
                            }
                            Ok(rows)
                        };
                        post(
                            hwnd,
                            Event::Extensions(request, collect().map_err(|e| e.to_string())),
                        );
                        Ok(())
                    },
                )),
            )
        }
    }
    pub fn install_bitwarden(&self, hwnd: HWND, path: &Path) -> WinResult<()> {
        let Some(popup) = ExtensionAction::manifest(path) else {
            post(
                hwnd,
                Event::BitwardenAdded(Err("No supported extension popup in this release.".into())),
            );
            return Ok(());
        };
        unsafe {
            self.profile()?.AddBrowserExtension(
                &HSTRING::from(path.as_os_str()),
                &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(
                    move |result, entry| {
                        let id = result
                            .map_err(|e| e.to_string())
                            .and_then(|_| {
                                entry.ok_or_else(|| "Missing extension handle.".to_string())
                            })
                            .and_then(|ext| string(|p| ext.Id(p)).map_err(|e| e.to_string()))
                            .and_then(|id| {
                                let action = ExtensionAction {
                                    label: "Bitwarden".into(),
                                    path: popup.clone(),
                                };
                                action
                                    .url(&id)
                                    .map(|_| (id, action))
                                    .ok_or_else(|| "Unexpected extension ID.".to_string())
                            });
                        post(hwnd, Event::BitwardenAdded(id));
                        Ok(())
                    },
                )),
            )
        }
    }
    pub fn install(&self, hwnd: HWND, folder: &str) -> WinResult<()> {
        let popup = ExtensionAction::manifest(Path::new(folder));
        unsafe {
            self.profile()?.AddBrowserExtension(
                &HSTRING::from(folder),
                &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |r, entry| {
                    if let (Ok(()), Some(ext), Some(path)) = (&r, entry, popup.as_ref()) {
                        let id = string(|p| ext.Id(p))?;
                        let label = crate::model::clean_title(&string(|p| ext.Name(p))?);
                        post(
                            hwnd,
                            Event::ExtensionAction(
                                id,
                                crate::tools::ExtensionAction {
                                    label,
                                    path: path.clone(),
                                },
                            ),
                        );
                    }
                    changed(hwnd, r)
                })),
            )
        }
    }
}
// The extension page is scoped to this short-lived controller. It is not a
// browser tab. Its URL, title and contents never enter the session or library.
pub struct Vault {
    controller: Control,
    pub external_link: Option<String>,
}
impl Vault {
    // Only the opt-in debug probe calls these in a newly created disposable profile.
    #[cfg(debug_assertions)]
    pub fn check_test_login(&self) {
        let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
        let script = r#"(() => {
            const label=document.body.innerText.includes('default password manager')?'skip':'log in';
            Array.from(document.querySelectorAll('button,a,[role=button]')).find(b=>b.innerText.trim().toLowerCase()===label)?.click();
        })()"#;
        unsafe {
            self.controller
                .0
                .CoreWebView2()
                .unwrap()
                .ExecuteScript(&HSTRING::from(script), &done)
                .unwrap();
        }
    }
    #[cfg(debug_assertions)]
    pub fn check_test_ready(&self) {
        let done = ExecuteScriptCompletedHandler::create(Box::new(|_, raw| {
            let _ = std::fs::write(
                "test-results/extension-ready.json",
                if raw == "true" { "true" } else { "false" },
            );
            Ok(())
        }));
        let script="location.protocol==='chrome-extension:' && !!document.querySelector('input[type=email]') && !!document.querySelector('input[type=password]')";
        unsafe {
            self.controller
                .0
                .CoreWebView2()
                .unwrap()
                .ExecuteScript(&HSTRING::from(script), &done)
                .unwrap();
        }
    }
    pub fn create(
        env: &Environment,
        hwnd: HWND,
        parent: HWND,
        ticket: u64,
        page: String,
    ) -> WinResult<()> {
        let ready =
            CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |status, ctl| {
                let result = status
                    .map_err(|e| e.to_string())
                    .and_then(|_| ctl.ok_or_else(|| "No extension controller.".to_string()))
                    .and_then(|ctl| {
                        unsafe { Self::new(ctl, hwnd, ticket, &page) }.map_err(|e| e.to_string())
                    });
                post(hwnd, Event::VaultReady(ticket, result));
                Ok(())
            }));
        unsafe { env.CreateCoreWebView2Controller(parent, &ready) }
    }
    unsafe fn new(
        ctl: ICoreWebView2Controller,
        hwnd: HWND,
        ticket: u64,
        url: &str,
    ) -> WinResult<Self> {
        let panel = Self {
            controller: Control(ctl),
            external_link: None,
        };
        let controller = &panel.controller.0;
        controller.SetIsVisible(false)?;
        let core = controller.CoreWebView2()?;
        let settings = core.Settings()?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsWebMessageEnabled(false)?;
        if let Ok(s) = settings.cast::<ICoreWebView2Settings4>() {
            s.SetIsPasswordAutosaveEnabled(false)?;
            s.SetIsGeneralAutofillEnabled(false)?;
        }
        let page = url.to_owned();
        core.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let target = string(|p| a.Uri(p))?;
                    if !ExtensionAction::allows(&page, &target) {
                        a.SetCancel(true)?;
                    }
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
                    if !ok.as_bool() {
                        post(hwnd, Event::VaultClosed(ticket, true));
                    }
                }
                Ok(())
            })),
            &mut 0,
        )?;
        let extension_source = url.to_string();
        core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    a.SetHandled(true)?;
                    let mut user = BOOL::default();
                    a.IsUserInitiated(&mut user)?;
                    let target = string(|p| a.Uri(p))?;
                    // Profile-wide startup events can be routed to any controller.
                    // Only allow a user gesture from this exact extension document.
                    let own_frame = a
                        .cast::<ICoreWebView2NewWindowRequestedEventArgs3>()
                        .and_then(|req| req.OriginalSourceFrameInfo())
                        .and_then(|frame| string(|p| frame.Source(p)))
                        .is_ok_and(|s| ExtensionAction::allows(&extension_source, &s));
                    if own_frame
                        && user.as_bool()
                        && model::web(&target)
                        && target.starts_with("https://")
                    {
                        post(hwnd, Event::ExtensionLink(ticket, target));
                    }
                }
                Ok(())
            })),
            &mut 0,
        )?;
        core.add_WindowCloseRequested(
            &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                post(hwnd, Event::VaultClosed(ticket, false));
                Ok(())
            })),
            &mut 0,
        )?;
        controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                if let Some(a) = args {
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                    a.KeyEventKind(&mut kind)?;
                    let mut key = 0;
                    a.VirtualKey(&mut key)?;
                    if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                        && (key == 0x1b || shortcut(key) == Some(crate::Action::Bitwarden))
                    {
                        a.SetHandled(true)?;
                        post(hwnd, Event::VaultClosed(ticket, false));
                    }
                }
                Ok(())
            })),
            &mut 0,
        )?;
        core.Navigate(&HSTRING::from(url))?;
        Ok(panel)
    }
    pub fn position(&self, rect: RECT, visible: bool) {
        unsafe {
            let _ = self.controller.0.SetBounds(rect);
            let _ = self.controller.0.SetIsVisible(visible);
        }
    }
    pub fn focus(&self) {
        unsafe {
            let _ = self
                .controller
                .0
                .MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }
}
pub fn choose_extension(hwnd: HWND) -> Option<String> {
    use windows::Win32::{System::Com::*, UI::Shell::*};
    unsafe {
        let d: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(
            FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT,
        )
        .ok()?;
        d.SetTitle(&HSTRING::from(
            "Choose an unpacked extension folder containing manifest.json",
        ))
        .ok()?;
        d.Show(Some(hwnd)).ok()?;
        let text =
            CoTaskMemPWSTR::from(d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?);
        Some(text.to_string())
    }
}

#[cfg(debug_assertions)]
impl Page {
    // Browser-generated pointer events for the local, debug-only popup fixture.
    pub fn test_click(&self) -> WinResult<()> {
        for kind in ["mousePressed", "mouseReleased"] {
            let p = serde_json::json!({"type": kind, "button":"left", "x": 40, "y": 40, "clickCount":1});
            unsafe {
                self.core.CallDevToolsProtocolMethod(
                    &HSTRING::from("Input.dispatchMouseEvent"),
                    &HSTRING::from(p.to_string()),
                    &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
                )?;
            }
        }
        Ok(())
    }
    // DirectComposition content can be absent from GetDC on a noninteractive desktop.
    // Only the isolated local regression pages use this in-process preview.
    pub fn test_preview(&self, path: &Path) -> WinResult<()> {
        use windows::Win32::{System::Com::*, UI::Shell::SHCreateStreamOnFileEx};
        unsafe {
            let stream = SHCreateStreamOnFileEx(
                &HSTRING::from(path.as_os_str()),
                (STGM_CREATE | STGM_WRITE | STGM_SHARE_EXCLUSIVE).0,
                0,
                true,
                None,
            )?;
            self.core.CapturePreview(
                COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                &stream,
                &CapturePreviewCompletedHandler::create(Box::new(|hr| hr)),
            )
        }
    }
    pub fn test_process_ids(&self) -> WinResult<Vec<u32>> {
        unsafe {
            let env = self.core.cast::<ICoreWebView2_2>()?.Environment()?;
            let processes = env.cast::<ICoreWebView2Environment8>()?.GetProcessInfos()?;
            let mut count = 0;
            processes.Count(&mut count)?;
            let mut ids = vec![std::process::id()];
            for i in 0..count {
                let mut pid = 0;
                processes.GetValueAtIndex(i)?.ProcessId(&mut pid)?;
                if pid > 0 {
                    ids.push(pid as u32);
                }
            }
            ids.sort_unstable();
            ids.dedup();
            Ok(ids)
        }
    }
    pub fn check_bounds(&self, bounds: RECT) -> bool {
        let mut current = RECT::default();
        unsafe { self.ctl.0.Bounds(&mut current).is_ok() && current == bounds }
    }
    // Query the runtime itself so tests cover COM effects, not just UI state.
    pub fn check_profile(&self, visible: bool, low: bool, muted: bool, paused: bool) -> bool {
        let check = || -> WinResult<bool> {
            unsafe {
                let mut shown = BOOL::default();
                let mut silent = BOOL::default();
                let mut suspend = BOOL::default();
                let mut level = COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL;
                self.ctl.0.IsVisible(&mut shown)?;
                self.core.cast::<ICoreWebView2_8>()?.IsMuted(&mut silent)?;
                self.core
                    .cast::<ICoreWebView2_3>()?
                    .IsSuspended(&mut suspend)?;
                self.core
                    .cast::<ICoreWebView2_19>()?
                    .MemoryUsageTargetLevel(&mut level)?;
                Ok(shown.as_bool() == visible
                    && silent.as_bool() == muted
                    && suspend.as_bool() == paused
                    && (level == COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW) == low)
            }
        };
        check().unwrap_or(false)
    }
}

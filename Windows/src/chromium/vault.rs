//! Short-lived WebView2 controller for an extension's action popup.
use super::*;

// The extension page is scoped to this short-lived controller. It is not a
// browser tab. Its URL, title and contents never enter the session or library.
pub struct Vault {
    controller: Control,
    pub external_link: Option<String>,
}
impl Vault {
    #[cfg(debug_assertions)]
    pub(crate) fn fixture_status(&self, expected: &str) -> bool {
        // Used exclusively by the isolated offline popup probe.
        unsafe {
            self.controller
                .0
                .CoreWebView2()
                .and_then(|c| string(|out| c.DocumentTitle(out)))
                .is_ok_and(|title| title == expected)
        }
    }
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

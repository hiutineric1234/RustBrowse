//! Startup and shutdown for one main, private, or Play window. The message
//! loop runs inside this scope so its resources live as long as the window.
use super::{input, post, shutdown, window, APP, PRIVATE_TAB};
#[cfg(debug_assertions)]
use crate::probe;
use crate::{appearance, default_browser, edit, model, private, Action, App, Event};
use std::path::{Path, PathBuf};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        System::{
            LibraryLoader::{GetModuleHandleW, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
            Threading::CreateMutexW,
        },
        UI::{Controls::RichEdit::MSFTEDIT_CLASS, HiDpi::*, WindowsAndMessaging::*},
    },
};

// Keep the normal instance names compatible with the previous release.
// A redirected local data root (e.g. an isolated desktop fixture) has its
// own tabs and must not activate, or send a URL to, the ordinary browser.
fn instance_name(base: &Path, private: bool, play: bool) -> HSTRING {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    let kind = if private {
        "Incognito"
    } else if play {
        "Play"
    } else {
        "Windows"
    };
    let mut name = format!("Local\\SableCanvas.{kind}.v1");
    let normal = unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppData, KF_FLAG_DEFAULT, None) }
        .ok()
        .map(|p| PathBuf::from(webview2_com::CoTaskMemPWSTR::from(p).to_string()));
    if let (Some(actual), Some(default)) = (base.parent(), normal.as_deref()) {
        if actual != default {
            if let (Ok(dir), Ok(regular)) = (actual.canonicalize(), default.canonicalize()) {
                let key = dir.to_string_lossy().to_lowercase();
                if key != regular.to_string_lossy().to_lowercase() {
                    let mut hash = DefaultHasher::new();
                    key.hash(&mut hash);
                    name.push_str(&format!(".{:016x}", hash.finish()));
                }
            }
        }
    }
    HSTRING::from(name)
}

pub(super) fn init() -> Result<(), String> {
    let argv: Vec<_> = if cfg!(feature = "canvas-preview") {
        // Keep a preview separate even if it is double-clicked or handed a URL.
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        std::env::set_current_dir(exe.parent().ok_or("Missing preview folder")?)
            .map_err(|e| e.to_string())?;
        vec!["--sable-probe".to_string(), "--canvas-only".to_string()]
    } else {
        std::env::args().skip(1).collect()
    };
    if let [arg] = argv.as_slice() {
        if matches!(arg.as_str(), "--register-browser" | "--unregister-browser") {
            return default_browser::register(arg == "--register-browser");
        }
    }
    let address = default_browser::address(&argv)?;
    let private = argv.iter().any(|a| a == "--incognito");
    let play = !private && argv.iter().any(|a| a == "--play");
    #[cfg(debug_assertions)]
    let resume = argv
        .iter()
        .find_map(|v| v.strip_prefix("--sable-resume="))
        .and_then(|s| s.parse::<u64>().ok());
    #[cfg(debug_assertions)]
    let test = resume.is_some() || argv.iter().any(|v| v == "--sable-probe");
    #[cfg(not(debug_assertions))]
    let test = false;
    let user_folder = || -> Result<PathBuf, String> {
        Ok(PathBuf::from(
            std::env::var_os("LOCALAPPDATA").ok_or("Local application data folder is missing.")?,
        )
        .join("SableCanvas"))
    };
    #[cfg(debug_assertions)]
    let base = if test {
        probe::test_folder(resume, play)?
    } else {
        user_folder()?
    };
    #[cfg(not(debug_assertions))]
    let base = user_folder()?;
    let windual = appearance::Source::new(&base, test);
    unsafe {
        let class = if test && play {
            w!("Sable.ProbePlay")
        } else if test {
            w!("Sable.Probe")
        } else if private {
            w!("SableCanvas.Incognito")
        } else if play {
            w!("SableCanvas.Play")
        } else {
            w!("SableCanvas.Window")
        };
        if !test {
            let name = instance_name(&base, private, play);
            let _instance = CreateMutexW(None, false, &name).map_err(|e| e.to_string())?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(_instance);
                if let Ok(w) = FindWindowW(class, PCWSTR::null()) {
                    if IsIconic(w).as_bool() {
                        let _ = ShowWindow(w, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(w);
                    if private {
                        let _ = PostMessageW(Some(w), PRIVATE_TAB, WPARAM(0), LPARAM(0));
                    } else if !play && address.is_some_and(|url| !default_browser::send(w, url)) {
                        return Err("The browser could not receive this link. If Sable was updated, restart it and try again.".into());
                    }
                } else if address.is_some() && !play && !private {
                    return Err("Sable is still starting. Please open the link again.".into());
                }
                return Ok(());
            }
        }
        let base = if play { base.join("Play") } else { base };
        // Carry appearance and search choices into temporary profiles, never browsing data.
        let choices = (private || play).then(|| {
            let regular = if play {
                base.parent().unwrap_or(&base)
            } else {
                &base
            };
            let prefs = model::Prefs::load(&regular.join("Preferences.json"));
            (
                prefs.search,
                prefs.compact_tabs,
                prefs.hover_tabs,
                prefs.large_text,
                prefs.tab_font,
                prefs.tool_names,
                prefs.keys,
            )
        });
        let scratch = if private {
            Some(private::Scratch::new(&base)?)
        } else {
            None
        };
        let base = scratch
            .as_ref()
            .map(|p| p.path().to_owned())
            .unwrap_or(base);
        let instance = HINSTANCE(GetModuleHandleW(None).map_err(|e| e.to_string())?.0);
        let wc = WNDCLASSW {
            hInstance: instance,
            lpfnWndProc: Some(window::procedure),
            lpszClassName: class,
            hIcon: LoadIconW(Some(instance), PCWSTR(101 as *const u16)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err("Could not register Sable.".into());
        }
        let d = GetDpiForSystem() as f32 / 96.;
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let ww = ((1190. * d) as i32).min(sw - 44);
        let wh = ((812. * d) as i32).min(sh - 94);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            if cfg!(feature = "canvas-preview") {
                w!("Sable Canvas  ·  Preview")
            } else if private {
                w!("Sable Canvas  ·  Incognito")
            } else if play {
                w!("Sable Canvas  ·  Play")
            } else {
                w!("Sable Canvas")
            },
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (sw - ww) / 2,
            (sh - wh - 32).max(0) / 2,
            ww,
            wh,
            None,
            None,
            Some(instance),
            None,
        )
        .map_err(|e| e.to_string())?;
        let _rich_edit = LoadLibraryExW(w!("msftedit.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
            .map_err(|e| e.to_string())?;
        let edit = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            MSFTEDIT_CLASS,
            w!(""),
            WS_CHILD | WS_CLIPSIBLINGS | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0,
            0,
            20,
            20,
            Some(hwnd),
            Some(HMENU(301 as _)),
            Some(instance),
            None,
        )
        .map_err(|e| e.to_string())?;
        edit::install(edit, false)?;
        let mut app = App::new(hwnd, edit, base, play, private, windual)?;
        app.game.init(test, play, &argv);
        // Probes opt in to a layout explicitly. Regular browser windows start
        // in Canvas and then follow the last choice made in each space.
        app.canvas_default = !test && !play && !private;
        if let Some((search, compact, hover, large_text, tab_font, tool_names, keys)) = choices {
            app.prefs.keys = keys;
            app.prefs.search = search;
            app.prefs.compact_tabs = compact;
            app.prefs.hover_tabs = hover;
            app.prefs.large_text = large_text;
            app.prefs.tab_font = tab_font;
            app.prefs.tool_names = tool_names;
        }
        #[cfg(debug_assertions)]
        if test && !argv.iter().any(|a| a == "--game-child") {
            app.imports.source_root = app.base.join("SourceFixtures");
            if cfg!(feature = "canvas-preview") {
                probe::prepare_preview(&mut app)?;
            } else {
                app.probe = Some(probe::Probe::new(&app, resume.is_some()));
            }
        }
        app.apply_theme();
        app.layout();
        app.update_address();
        app.schedule();
        let dock_on_open = app.game.wants_dock();
        APP.with(|d| *d.borrow_mut() = Some(app));
        if !dock_on_open {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        }
        if let Some(url) = address.filter(|_| !private) {
            if !play && APP.with(|d| d.borrow().as_ref().is_some_and(|a| !a.home())) {
                post(hwnd, Event::Action(Action::New));
            }
            post(hwnd, Event::Action(Action::Go(url.to_owned())));
        } else {
            post(hwnd, Event::Restore);
        }
        post(hwnd, Event::Layout);
        input::message_loop(hwnd, edit);
        shutdown();
    }
    Ok(())
}

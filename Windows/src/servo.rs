//! Host the unmodified upstream build as a child window. The renderer keeps its
//! own trusted navigation controls. No debugging ports or injected scripts.
use std::{
    mem::size_of,
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use windows::{
    core::{BOOL, PCWSTR},
    Win32::{
        Foundation::*,
        System::{JobObjects::*, Threading::CREATE_NO_WINDOW},
        UI::WindowsAndMessaging::*,
    },
};

pub struct Servo {
    child: Child,
    job: HANDLE,
    pub view: HWND,
    started: Instant,
    visible: bool,
    bounds: RECT,
    pub bar: Option<crate::servo_bar::Bar>,
}
struct Find {
    pid: u32,
    found: HWND,
}
unsafe extern "system" fn by_pid(w: HWND, l: LPARAM) -> BOOL {
    let find = &mut *(l.0 as *mut Find);
    let mut pid = 0;
    GetWindowThreadProcessId(w, Some(&mut pid));
    if pid == find.pid && IsWindowVisible(w).as_bool() && GetWindow(w, GW_OWNER).is_err() {
        let mut r = RECT::default();
        if GetClientRect(w, &mut r).is_ok() && r.right > 90 && r.bottom > 50 {
            find.found = w;
            return BOOL(0);
        }
    }
    BOOL(1)
}
pub fn runtime() -> PathBuf {
    let path = std::env::current_exe().unwrap_or_default();
    let runtime = path.parent().unwrap_or(Path::new(".")).join("servo");
    #[cfg(debug_assertions)]
    if !runtime.join("servoshell.exe").is_file() {
        return Path::new(env!("CARGO_MANIFEST_DIR")).join(".tools/servo");
    }
    runtime
}
impl Servo {
    pub fn start(
        url: &str,
        base: &Path,
        oled: bool,
        width: i32,
        height: i32,
    ) -> Result<Self, String> {
        let dir = runtime();
        let path = dir.join("servoshell.exe");
        if !path.is_file() {
            return Err("Servo is missing. Keep the servo folder beside Sable Canvas.exe.".into());
        }
        if !crate::model::web(url) {
            return Err("Link not supported.".into());
        }
        let mut child = Command::new(path);
        child
            .current_dir(&dir)
            .arg("--no-native-titlebar")
            .arg("--temporary-storage")
            .arg(format!(
                "--window-size={}x{}",
                width.max(400),
                height.max(320)
            ))
            .arg(format!("--config-dir={}", base.join("Servo").display()))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW.0);
        #[cfg(debug_assertions)]
        if std::env::args().any(|a| a == "--sable-probe") {
            if let Ok(log) = std::fs::File::create(base.join("servo.log")) {
                child.stderr(Stdio::from(log));
            }
        }
        if oled && dir.join("sable-dark.css").is_file() {
            child.arg("--user-stylesheet=sable-dark.css");
        }
        let child = child
            .arg(url)
            .spawn()
            .map_err(|e| format!("Cannot start Servo. {e}"))?;
        let mut job = HANDLE::default();
        unsafe {
            // Only the process we just created can enter this private job.
            if let Ok(j) = CreateJobObjectW(None, PCWSTR::null()) {
                let mut cfg = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                cfg.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                if SetInformationJobObject(
                    j,
                    JobObjectExtendedLimitInformation,
                    &cfg as *const _ as _,
                    size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                )
                .is_ok()
                    && AssignProcessToJobObject(j, HANDLE(child.as_raw_handle())).is_ok()
                {
                    job = j;
                } else {
                    let _ = CloseHandle(j);
                }
            }
        }
        Ok(Self {
            child,
            job,
            view: HWND::default(),
            started: Instant::now(),
            visible: false,
            bounds: RECT::default(),
            bar: None,
        })
    }
    pub fn attached(&self) -> bool {
        !self.view.0.is_null()
    }
    pub fn poll(&mut self, host: HWND) -> Result<bool, String> {
        if self.child.try_wait().ok().flatten().is_some() {
            return Err("Servo closed. Reload this page or choose Chromium.".into());
        }
        if self.attached() {
            return Ok(false);
        }
        if self.started.elapsed() > Duration::from_secs(15) {
            return Err("Servo took too long to open. Try Chromium.".into());
        }
        unsafe {
            let mut f = Find {
                pid: self.child.id(),
                found: HWND::default(),
            };
            let _ = EnumWindows(Some(by_pid), LPARAM(&mut f as *mut _ as isize));
            let w = f.found;
            if w.0.is_null() {
                return Ok(false);
            }
            let _ = ShowWindow(w, SW_HIDE);
            let style = GetWindowLongPtrW(w, GWL_STYLE) as u32;
            SetWindowLongPtrW(
                w,
                GWL_STYLE,
                ((style
                    & !(WS_POPUP
                        | WS_CAPTION
                        | WS_THICKFRAME
                        | WS_MINIMIZEBOX
                        | WS_MAXIMIZEBOX
                        | WS_SYSMENU)
                        .0)
                    | (WS_CHILD | WS_CLIPSIBLINGS).0) as isize,
            );
            let _ = SetParent(w, Some(host)); // an initially unowned window returns null on success too
            if GetParent(w).ok() != Some(host) {
                return Err("Windows could not dock Servo. Try Chromium.".into());
            }
            self.view = w;
            self.bar = crate::servo_bar::Bar::new(w, host, self.child.id());
            Ok(true)
        }
    }
    pub fn position(&mut self, r: RECT, show: bool) {
        if !self.attached() {
            return;
        }
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(self.view, Some(&mut pid));
            if self.child.id() != pid {
                return;
            }
            if show && self.bounds != r {
                let _ = SetWindowPos(
                    self.view,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_ASYNCWINDOWPOS,
                );
                self.bounds = r;
            }
            if self.visible != show {
                let _ = ShowWindowAsync(self.view, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
                self.visible = show;
                if let Some(bar) = &self.bar {
                    bar.show(show);
                }
            }
        }
    }
}
impl Drop for Servo {
    fn drop(&mut self) {
        unsafe {
            if self.attached() && self.child.try_wait().ok().flatten().is_none() {
                let mut pid = 0;
                GetWindowThreadProcessId(self.view, Some(&mut pid));
                if self.child.id() == pid {
                    let _ = ShowWindowAsync(self.view, SW_HIDE);
                    let _ = PostMessageW(Some(self.view), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            if !self.job.is_invalid() {
                let _ = CloseHandle(self.job);
            }
            if self.child.try_wait().ok().flatten().is_none() {
                let _ = self.child.kill();
            }
        }
    }
}

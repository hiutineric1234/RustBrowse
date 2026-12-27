//! Read only process IDs, frame identifiers and parent relationships from
//! the WebView2 environment. Never enumerate documents, URLs or page content.
use super::*;

pub(crate) fn play_processes(env: &Environment) -> WinResult<Vec<u32>> {
    unsafe {
        let list = env.cast::<ICoreWebView2Environment8>()?.GetProcessInfos()?;
        let mut count = 0;
        list.Count(&mut count)?;
        let mut ids = vec![std::process::id()];
        for i in 0..count {
            let mut pid = 0;
            list.GetValueAtIndex(i)?.ProcessId(&mut pid)?;
            if pid > 0 {
                ids.push(pid as u32);
            }
        }
        ids.sort_unstable();
        ids.dedup();
        Ok(ids)
    }
}

impl Page {
    pub(crate) fn main_frame(&self) -> Option<u32> {
        let mut id = 0;
        unsafe {
            self.core
                .cast::<ICoreWebView2_20>()
                .ok()?
                .FrameId(&mut id)
                .ok()?;
        }
        (id != 0).then_some(id)
    }
}

#[derive(Debug)]
pub(crate) struct Renderer {
    pub pid: u32,
    /// A zero owner means that a sibling frame could not be attributed.
    pub owners: Vec<u32>,
}

fn root(mut frame: ICoreWebView2FrameInfo) -> Option<u32> {
    // Bound work even for pathological nesting. Unknown owners prevent an
    // exclusive measurement from being attributed to a single game.
    for _ in 0..64 {
        unsafe {
            let info = frame.cast::<ICoreWebView2FrameInfo2>().ok()?;
            let mut kind = COREWEBVIEW2_FRAME_KIND::default();
            info.FrameKind(&mut kind).ok()?;
            if kind == COREWEBVIEW2_FRAME_KIND_MAIN_FRAME {
                let mut id = 0;
                info.FrameId(&mut id).ok()?;
                return (id != 0).then_some(id);
            }
            frame = info.ParentFrameInfo().ok()?;
        }
    }
    None
}

fn renderers(list: ICoreWebView2ProcessExtendedInfoCollection) -> WinResult<Vec<Renderer>> {
    let mut result = Vec::new();
    unsafe {
        let mut count = 0;
        list.Count(&mut count)?;
        for n in 0..count {
            let item = list.GetValueAtIndex(n)?;
            let process = item.ProcessInfo()?;
            let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
            process.Kind(&mut kind)?;
            if kind != COREWEBVIEW2_PROCESS_KIND_RENDERER {
                continue;
            }
            let mut pid = 0;
            process.ProcessId(&mut pid)?;
            if pid <= 0 {
                continue;
            }
            let it = item.AssociatedFrameInfos()?.GetIterator()?;
            let mut more = BOOL::default();
            it.HasCurrent(&mut more)?;
            let mut owners = Vec::new();
            while more.as_bool() {
                owners.push(root(it.GetCurrent()?).unwrap_or_default());
                it.MoveNext(&mut more)?;
            }
            owners.sort_unstable();
            owners.dedup();
            if !owners.is_empty() {
                result.push(Renderer {
                    pid: pid as u32,
                    owners,
                });
            }
        }
    }
    Ok(result)
}

pub(crate) fn request_renderers(env: &Environment, hwnd: HWND, epoch: u64) -> WinResult<()> {
    let done = GetProcessExtendedInfosCompletedHandler::create(Box::new(move |status, list| {
        let snapshot = status.ok().and(list).and_then(|list| renderers(list).ok());
        post(hwnd, Event::Renderers(epoch, snapshot));
        Ok(())
    }));
    unsafe {
        env.cast::<ICoreWebView2Environment13>()?
            .GetProcessExtendedInfos(&done)
    }
}

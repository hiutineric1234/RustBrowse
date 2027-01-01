//! Windows file selection and packaged transfer instructions.
// Open only the two packaged resources from a user click in the transfer screen.
pub fn open_help(guide: bool) -> Result<(), String> {
    use windows::{
        core::{w, HSTRING, PCWSTR},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let name = if guide {
        "Transfer guide.html"
    } else {
        "Sable Transfer"
    };
    let path = exe.with_file_name(name);
    if (guide && !path.is_file()) || (!guide && !path.join("manifest.json").is_file()) {
        return Err(format!(
            "Missing {name}. Extract the entire Sable ZIP first."
        ));
    }
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(path.as_os_str()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        return Err(format!("Open {name} next to Sable Canvas.exe."));
    }
    Ok(())
}
pub fn choose(hwnd: windows::Win32::Foundation::HWND) -> Option<std::path::PathBuf> {
    use windows::{
        core::w,
        Win32::{
            System::Com::*,
            UI::Shell::{Common::COMDLG_FILTERSPEC, *},
        },
    };
    unsafe {
        let dlg: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dlg.SetOptions(
            FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST | FOS_DONTADDTORECENT,
        )
        .ok()?;
        dlg.SetTitle(w!("Choose your bookmarks or browser export"))
            .ok()?;
        dlg.SetFileTypes(&[
            COMDLG_FILTERSPEC {
                pszName: w!("Browser data (HTML, JSON, Bookmarks)"),
                pszSpec: w!("*.html;*.htm;*.json;Bookmarks;AccountBookmarks"),
            },
            COMDLG_FILTERSPEC {
                pszName: w!("All files"),
                pszSpec: w!("*.*"),
            },
        ])
        .ok()?;
        dlg.Show(Some(hwnd)).ok()?;
        let path = webview2_com::CoTaskMemPWSTR::from(
            dlg.GetResult()
                .ok()?
                .GetDisplayName(SIGDN_FILESYSPATH)
                .ok()?,
        );
        Some(path.to_string().into())
    }
}

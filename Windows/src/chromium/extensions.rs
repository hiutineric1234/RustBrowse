//! Manage installed WebView2 extensions on the current profile.
use super::*;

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

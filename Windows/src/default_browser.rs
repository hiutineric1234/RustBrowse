//! Advertise only the web protocols Sable can open. Windows owns the user's
//! choice. The registered command accepts exactly one HTTP(S) address.
use crate::model;
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, HWND, LPARAM, WPARAM},
        System::{DataExchange::COPYDATASTRUCT, Registry::*},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

const REGISTERED: &str = r"Software\RegisteredApplications";
const CLIENT: &str = r"Software\Clients\StartMenuInternet\SableCanvas";
const PROGID: &str = "SableCanvas.Url";
const PROTOCOL: &str = r"Software\Classes\SableCanvas.Url";
const NAME: &str = "Sable Canvas";
const OPEN_URL: usize = u32::from_le_bytes(*b"SB01") as usize;

fn entries(exe: &str) -> Vec<(String, &'static str, String)> {
    let capabilities = format!(r"{CLIENT}\Capabilities");
    let icon = format!(r#""{exe}",0"#);
    vec![
        (PROTOCOL.into(), "", "Sable Canvas web link".into()),
        (PROTOCOL.into(), "URL Protocol", String::new()),
        (format!(r"{PROTOCOL}\DefaultIcon"), "", icon.clone()),
        (
            format!(r"{PROTOCOL}\Application"),
            "ApplicationName",
            NAME.into(),
        ),
        (
            format!(r"{PROTOCOL}\Application"),
            "ApplicationIcon",
            icon.clone(),
        ),
        (
            format!(r"{PROTOCOL}\shell\open\command"),
            "",
            format!(r#""{exe}" --open-url "%1""#),
        ),
        (CLIENT.into(), "", NAME.into()),
        (format!(r"{CLIENT}\DefaultIcon"), "", icon.clone()),
        (
            format!(r"{CLIENT}\shell\open\command"),
            "",
            format!(r#""{exe}""#),
        ),
        (capabilities.clone(), "ApplicationName", NAME.into()),
        (
            capabilities.clone(),
            "ApplicationDescription",
            "Browse web links in Sable Canvas.".into(),
        ),
        (capabilities.clone(), "ApplicationIcon", icon),
        (
            format!(r"{capabilities}\Startmenu"),
            "StartMenuInternet",
            "SableCanvas".into(),
        ),
        (
            format!(r"{capabilities}\URLAssociations"),
            "http",
            PROGID.into(),
        ),
        (
            format!(r"{capabilities}\URLAssociations"),
            "https",
            PROGID.into(),
        ),
        // Publish the entry only after its open command and protocol maps exist.
        (REGISTERED.into(), NAME, capabilities),
    ]
}

fn read(root: HKEY, key: &str, name: &str) -> windows::core::Result<Option<String>> {
    let key = HSTRING::from(key);
    let name = HSTRING::from(name);
    let mut buf = vec![0u16; 32768];
    let mut bytes = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            root,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if matches!(status, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
        return Ok(None);
    }
    status.ok()?;
    Ok(Some(String::from_utf16_lossy(
        &buf[..(bytes as usize / 2).saturating_sub(1)],
    )))
}

/// Offer the current portable copy for the signed-in user only. Removing
/// registration never deletes another program's association or its settings.
pub fn register(enable: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe
        .to_str()
        .ok_or("This Windows path cannot be registered.")?;
    write_registration(HKEY_CURRENT_USER, exe, enable)?;
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

fn write_registration(root: HKEY, exe: &str, enable: bool) -> Result<(), String> {
    let values = entries(exe);
    if !enable {
        // Refuse to remove a registration owned by a different portable copy.
        for (key, name, expected) in &values {
            if read(root, key, name)
                .map_err(|e| e.to_string())?
                .is_some_and(|v| v != *expected)
            {
                return Err("A different browser registration was found. Nothing removed.".into());
            }
        }
    }
    for (key, name, value) in if enable {
        values
    } else {
        values.into_iter().rev().collect()
    } {
        let (path, name) = (HSTRING::from(key), HSTRING::from(name));
        let value = HSTRING::from(value);
        let status = unsafe {
            if enable {
                RegSetKeyValueW(
                    root,
                    &path,
                    &name,
                    REG_SZ.0,
                    Some(value.as_ptr().cast()),
                    ((value.len() + 1) * 2) as u32,
                )
            } else {
                RegDeleteKeyValueW(root, &path, &name)
            }
        };
        if !enable && matches!(status, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
            continue;
        }
        status.ok().map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn open_settings(hwnd: HWND) -> Result<(), String> {
    register(true)?;
    let result = unsafe {
        ShellExecuteW(
            Some(hwnd),
            w!("open"),
            w!("ms-settings:defaultapps?registeredAppUser=Sable%20Canvas"),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if result.0 as isize <= 32 {
        return Err("Go to Settings > Apps > Default apps and search for Sable Canvas.".into());
    }
    Ok(())
}

pub fn address(argv: &[String]) -> Result<Option<&str>, String> {
    if argv.iter().any(|s| s == "--open-url") {
        return match argv {
            [flag, url] if flag == "--open-url" && model::navigable(url) => Ok(Some(url)),
            _ => Err("Sable can open one HTTP or HTTPS link at a time.".into()),
        };
    }
    Ok(argv
        .iter()
        .find(|s| model::navigable(s))
        .map(String::as_str))
}

/// Copy a bounded URL to the ordinary browser's message queue. No command
/// line, local file, or private/profile switch can arrive through this path.
pub fn send(hwnd: HWND, url: &str) -> bool {
    if !model::navigable(url) {
        return false;
    }
    let packet = COPYDATASTRUCT {
        dwData: OPEN_URL,
        cbData: url.len() as u32,
        lpData: url.as_ptr().cast_mut().cast(),
    };
    let mut accepted = 0;
    let sent = unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_COPYDATA,
            WPARAM(0),
            LPARAM(&packet as *const _ as isize),
            SMTO_ABORTIFHUNG | SMTO_BLOCK | SMTO_ERRORONEXIT,
            3000,
            Some(&mut accepted),
        )
    };
    sent.0 != 0 && accepted == 1
}

// WM_COPYDATA owns this buffer until the window procedure returns.
pub unsafe fn receive(lp: LPARAM) -> Option<String> {
    if lp.0 == 0 {
        return None;
    }
    let packet = &*(lp.0 as *const COPYDATASTRUCT);
    let size = packet.cbData as usize;
    if packet.dwData != OPEN_URL
        || !(1..=model::MAX_ADDRESS).contains(&size)
        || packet.lpData.is_null()
    {
        return None;
    }
    let bytes = std::slice::from_raw_parts(packet.lpData.cast::<u8>(), size);
    let url = std::str::from_utf8(bytes).ok()?;
    model::navigable(url).then(|| url.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_is_scoped_and_quoted() {
        let entries = entries(r"C:\A folder\測試\Sable.exe");
        assert!(entries.iter().all(|(path, _, _)| path == REGISTERED
            || path.starts_with(CLIENT)
            || path.starts_with(PROTOCOL)));
        let command = entries
            .iter()
            .find(|(k, _, _)| k.starts_with(PROTOCOL) && k.ends_with("command"))
            .unwrap();
        assert_eq!(command.2, r#""C:\A folder\測試\Sable.exe" --open-url "%1""#);
        assert_eq!(
            entries
                .iter()
                .filter(|(k, _, v)| k.ends_with("URLAssociations") && v == PROGID)
                .count(),
            2
        );
        assert_eq!(entries.last().unwrap().0, REGISTERED);
    }
    #[test]
    fn portable_settings_open_the_registered_canvas_name_for_only_web_links() {
        let rows = entries(r"C:\Test folder\Sable Canvas.exe");
        let app = rows.iter().find(|(key, _, _)| key == REGISTERED).unwrap();
        assert_eq!(app.1, "Sable Canvas");
        let links = rows
            .iter()
            .filter(|(key, _, _)| key.ends_with("URLAssociations"))
            .map(|(_, name, handler)| (*name, handler.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            links,
            vec![("http", "SableCanvas.Url"), ("https", "SableCanvas.Url")]
        );
        assert!(rows.iter().all(|(key, _, _)| !key.contains("UserChoice")));
    }
    #[test]
    fn registration_round_trip_in_a_disposable_application_hive() {
        // Pass an application hive explicitly. No HKCU remapping, shell
        // notification, changes to user associations or elevated access.
        let dir = tempfile::tempdir().unwrap();
        let file = HSTRING::from(dir.path().join("registration.dat").as_os_str());
        let mut root = HKEY::default();
        unsafe {
            RegLoadAppKeyW(&file, &mut root, KEY_ALL_ACCESS.0, REG_PROCESS_APPKEY, None)
                .ok()
                .unwrap()
        };
        struct Hive(HKEY);
        impl Drop for Hive {
            fn drop(&mut self) {
                unsafe {
                    let _ = RegCloseKey(self.0);
                }
            }
        }
        let _owned = Hive(root);
        let exe = r"C:\測試 Portable\Sable.exe";
        write_registration(root, exe, true).unwrap();
        write_registration(root, exe, true).unwrap();
        assert!(write_registration(root, r"D:\Other\Sable.exe", false).is_err());
        for (key, name, value) in entries(exe) {
            assert_eq!(read(root, &key, name).unwrap(), Some(value));
        }
        write_registration(root, exe, false).unwrap();
        write_registration(root, exe, false).unwrap();
        for (key, name, _) in entries(exe) {
            assert_eq!(read(root, &key, name).unwrap(), None);
        }
    }

    #[test]
    fn shell_link_is_a_single_web_address() {
        let url = "https://測試.example/path?x=1&y=%20#話題";
        let args = vec!["--open-url".into(), url.into()];
        assert_eq!(address(&args).unwrap(), Some(url));
        for bad in [
            "file:///C:/private",
            "javascript:void(0)",
            "--play",
            "http://user@example.org",
            "https://example.com/\n",
            "data:text/plain,example",
        ] {
            assert!(address(&["--open-url".into(), bad.into()]).is_err());
        }
        let mut args = args;
        args.push("--incognito".into());
        assert!(address(&args).is_err());
    }
}

//! Isolated profiles and a loopback server for deterministic test pages.
//! A reopened session must come back to the same local origin and expected path.
use super::{popups, App};
use std::{fs, io::Write, net::TcpListener, path::PathBuf, time::Duration};

// Windows reuses process IDs. Reserve a fresh folder atomically for every
// probe, then allow only an explicit restart to use that same profile.
pub fn test_folder(resume: Option<u64>, play: bool) -> Result<PathBuf, String> {
    let parent = std::env::current_dir()
        .map_err(|e| e.to_string())?
        .join("test-results");
    fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    if let Some(id) = resume {
        let path = parent.join(format!("profile-{id}"));
        return path
            .join("Session.json")
            .is_file()
            .then_some(path)
            .ok_or_else(|| "Missing test session.".into());
    }
    loop {
        let mut key = [0u8; 8];
        getrandom::fill(&mut key).map_err(|e| e.to_string())?;
        let id = u64::from_le_bytes(key);
        let path = parent.join(format!("profile-{id}"));
        match fs::create_dir(&path) {
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err.to_string()),
            Ok(()) => {
                if !play {
                    fs::write(parent.join("test-profile.txt"), id.to_string())
                        .map_err(|e| e.to_string())?;
                }
                return Ok(path);
            }
        }
    }
}

pub(super) fn server(resume: Option<(&str, &str)>) -> String {
    let port = if let Some((address, path)) = resume {
        let url = url::Url::parse(address).unwrap();
        assert_eq!(url.host_str(), Some("127.0.0.1"));
        assert_eq!(url.path(), path);
        url.port().unwrap()
    } else {
        0
    };
    let svc = TcpListener::bind(("127.0.0.1", port)).unwrap();
    let server = format!("http://{}/", svc.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut conn in svc.incoming().flatten() {
            let _ = conn.set_read_timeout(Some(Duration::from_secs(2)));
            let buf = popups::request(&mut conn);
            if buf.starts_with(b"GET /long ") {
                let _=write!(conn,"HTTP/1.1 302 Found\r\nLocation: /destination?signature={}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n","a".repeat(5400));
                continue;
            }
            let text = r#"<!doctype html><title>Sable local page</title><style>:root{color-scheme:dark}body{margin:8%;background:#0d1717;color:#cce5dc;font:18px system-ui}h1{color:#92dfbb}a{color:#a9bee9}</style><h1>Local test page</h1><p>Running offline in Sable.</p><a href="/another">Next page</a><br><br><input placeholder="Test input">"#;
            let text = if buf.starts_with(b"GET /pane-")
                && (cfg!(feature = "canvas-preview")
                    || std::env::args().any(|arg| arg == "--motion-only" || arg == "--canvas-only"))
            {
                let mut page = include_str!("../../tests/studio.html").to_owned();
                if std::env::args().any(|arg| arg == "--canvas-only") {
                    page.push_str(
                        r#"<script>addEventListener('mousedown',()=>{
                        const old=document.title;
                        document.title='Pressed '+old;
                        setTimeout(()=>document.title=old,1600);
                    },{once:true});</script>"#,
                    );
                }
                page
            } else if buf.starts_with(b"GET /pane-") {
                include_str!("../../tests/pane.html").to_owned()
            } else if buf.starts_with(b"GET /opener ")
                || buf.starts_with(b"GET /results ")
                || buf.starts_with(b"GET /receiver ")
                || (buf.starts_with(b"POST /receipt ")
                    && buf.ends_with(b"\r\n\r\ntest=hello+world"))
            {
                include_str!("../../tests/windows.html").to_string()
            } else if buf.starts_with(b"GET /destination?signature=") {
                "<title>Long redirect</title>".to_string()
            } else if buf.starts_with(b"GET /motion ") {
                include_str!("../../tests/motion.html").to_string()
            } else if buf.starts_with(b"GET /web-audio ") {
                include_str!("../../tests/web-audio.html").to_string()
            } else if buf.starts_with(b"GET /silent ") {
                include_str!("../../tests/media.html").to_string()
            } else if buf.starts_with(b"GET /another ") {
                text.replace("Sable local page", "Second local page")
            } else if buf.starts_with(b"GET /servo-start ") {
                text.replace(
                    "<title>",
                    r#"<meta http-equiv="refresh" content="1;url=/another"><title>"#,
                )
            } else {
                text.to_string()
            };
            let _=write!(conn,"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",text.len());
        }
    });
    server
}

impl super::Probe {
    pub(super) fn silent_recording(a: &App) -> PathBuf {
        let mut bytes = b"RIFF".to_vec();
        let len = 160000u32;
        bytes.extend((36 + len).to_le_bytes());
        bytes.extend(b"WAVEfmt ");
        bytes.extend(16u32.to_le_bytes());
        bytes.extend([1, 0, 1, 0]);
        bytes.extend(8000u32.to_le_bytes());
        bytes.extend(8000u32.to_le_bytes());
        bytes.extend([1, 0, 8, 0]);
        bytes.extend(b"data");
        bytes.extend(len.to_le_bytes());
        bytes.resize(44 + len as usize, 128);
        let path = a.base.join("Silence.wav");
        fs::write(&path, bytes).unwrap();
        path
    }
}

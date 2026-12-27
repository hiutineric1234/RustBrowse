use crate::model::{Data, Library, LIMIT};
use qrcode::{EcLevel, QrCode};
use rustls::{pki_types::PrivatePkcs8KeyDer, ServerConfig, ServerConnection, StreamOwned};
use sha2::{Digest, Sha256};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpListener, TcpStream, UdpSocket},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;

pub type Shared = Arc<Mutex<Library>>;
pub const TTL: u64 = 120;
pub fn local_ip() -> Result<Ipv4Addr, String> {
    // Query the routing table through an unconnected-to-the-wire UDP socket. No datagrams sent.
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    sock.connect("192.0.2.1:9")
        .map_err(|_| "Connect to a private Wi-Fi network and try again.")?;
    match sock.local_addr().map_err(|e| e.to_string())?.ip() {
        std::net::IpAddr::V4(a) if a.is_private() => Ok(a),
        _ => Err("No private IPv4 network found. Check Wi-Fi or VPN settings.".into()),
    }
}
pub struct Pair {
    pub qr: QrCode,
    pub ip: Ipv4Addr,
    pub until: Instant,
    pub done: mpsc::Receiver<Result<usize, String>>,
    stop: Arc<AtomicBool>,
    active: Arc<Mutex<Option<TcpStream>>>,
    #[cfg(test)]
    info: String,
    #[cfg(test)]
    cert: rustls::pki_types::CertificateDer<'static>,
}
fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}
// Pick the same TLS provider used by rcgen. This GNU/Windows build uses the
// ring backend and the TLS groups supported by the Android system provider.
#[allow(
    deprecated,
    reason = "ring has no post-quantum groups and is the backend enabled for this target"
)]
pub(crate) fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    rustls::crypto::ring::default_provider().into()
}
impl Pair {
    pub fn open(library: Shared, ip: Ipv4Addr, advertised: Ipv4Addr) -> Result<Self, String> {
        if !(ip.is_private() || ip.is_loopback())
            || !(advertised.is_private() || advertised.is_loopback())
        {
            return Err("A private network is required.".into());
        }
        let listener = TcpListener::bind(SocketAddrV4::new(ip, 0)).map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let key = rcgen::generate_simple_self_signed(vec![advertised.to_string()])
            .map_err(|e| e.to_string())?;
        let cert = key.cert.der().clone();
        let config = ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_no_client_auth()
            .with_single_cert(
                vec![cert.clone()],
                PrivatePkcs8KeyDer::from(key.signing_key.serialize_der()).into(),
            )
            .map_err(|e| e.to_string())?;
        let mut token = [0; 32];
        getrandom::fill(&mut token).map_err(|e| e.to_string())?;
        let info = format!(
            "SABLE1|{advertised}|{port}|{}|{}",
            hex(&Sha256::digest(&cert)),
            hex(&token)
        );
        let qr = QrCode::with_error_correction_level(info.as_bytes(), EcLevel::M)
            .map_err(|e| e.to_string())?;
        let until = Instant::now() + Duration::from_secs(TTL);
        let shutdown = Arc::new(AtomicBool::new(false));
        let stop = shutdown.clone();
        let active = Arc::new(Mutex::new(None));
        let current = active.clone();
        let (sender, done) = mpsc::channel();
        std::thread::Builder::new().name("sable-sync".into()).spawn(move || {
            let config = Arc::new(config);
            let closed = || stop.load(Ordering::Acquire) || Instant::now() >= until;
            while !closed() {
                match listener.accept() {
                    Ok((socket, peer)) => {
                        if !matches!(peer.ip(),std::net::IpAddr::V4(x) if x.is_private()||x.is_loopback())
                        {
                            continue;
                        }
                        *current.lock().unwrap() = socket.try_clone().ok();
                        if closed() {
                            break;
                        }
                        let result = exchange(socket, config.clone(), &token, &library, closed);
                        *current.lock().unwrap() = None;
                        if let Some(completed) = result {
                            let _ = sender.send(completed);
                            return;
                        }
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(100))
                    }
                    Err(e) => {
                        let _ = sender.send(Err(e.to_string()));
                        return;
                    }
                }
            }
            let _ = sender.send(Err("Code expired. Open sync to try again.".into()));
        }).map_err(|err| err.to_string())?;
        Ok(Self {
            qr,
            ip: advertised,
            until,
            done,
            stop: shutdown,
            active,
            #[cfg(test)]
            info,
            #[cfg(test)]
            cert,
        })
    }
}
impl Drop for Pair {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(socket) = self.active.lock().unwrap().take() {
            let _ = socket.shutdown(std::net::Shutdown::Both);
        }
    }
}
fn read_frame(r: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut n = [0; 4];
    r.read_exact(&mut n)?;
    let len = u32::from_be_bytes(n) as usize;
    if !(1..=LIMIT).contains(&len) {
        return Err(io::Error::other("Unsupported library size"));
    }
    let mut b = vec![0; len];
    r.read_exact(&mut b)?;
    Ok(b)
}
fn write_frame(w: &mut impl Write, buf: &[u8]) -> io::Result<()> {
    w.write_all(&(buf.len() as u32).to_be_bytes())?;
    w.write_all(buf)?;
    w.flush()
}
/// The library can still be in use by an import when a valid frame arrives.
/// Observe expiry after waiting for its lock, before starting a durable merge.
fn merge_received(
    bytes: &[u8],
    lib: &Shared,
    closed: impl Fn() -> bool,
) -> Result<(Vec<u8>, usize), String> {
    let remote: Data =
        serde_json::from_slice(bytes).map_err(|_| "Phone sent an invalid library.")?;
    if closed() {
        return Err("Sync cancelled or expired.".into());
    }
    let mut store = lib.lock().map_err(|_| "Library unavailable")?;
    if closed() {
        return Err("Sync cancelled or expired.".into());
    }
    let reply = store.merge(&remote)?;
    Ok((
        reply,
        store.data.items.iter().filter(|i| !i.deleted).count(),
    ))
}

fn exchange(
    socket: TcpStream,
    config: Arc<ServerConfig>,
    token: &[u8; 32],
    lib: &Shared,
    closed: impl Fn() -> bool,
) -> Option<Result<usize, String>> {
    socket.set_nonblocking(false).ok()?;
    socket.set_read_timeout(Some(Duration::from_secs(6))).ok()?;
    socket
        .set_write_timeout(Some(Duration::from_secs(6)))
        .ok()?;
    let mut io = StreamOwned::new(ServerConnection::new(config).ok()?, socket);
    let mut presented = [0u8; 32];
    io.read_exact(&mut presented).ok()?;
    if closed() || !bool::from(presented.ct_eq(token)) {
        return None;
    }
    // A valid code is single-use, including when the phone disconnects mid-transfer.
    Some((|| -> Result<usize, String> {
        let bytes = read_frame(&mut io).map_err(|e| e.to_string())?;
        let (answer, count) = merge_received(&bytes, lib, closed)?;
        write_frame(&mut io, &answer).map_err(|_| "Saved here. Reconnect to finish on phone.")?;
        let mut ack = [0u8; 1];
        if io.read_exact(&mut ack).is_err() || ack[0] != 1 {
            return Err("Phone did not confirm. Sync again.".into());
        }
        Ok(count)
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, net::SocketAddr};
    const PHONE: &[u8] = br#"{"version":1,"items":[{"kind":"tab","title":"Android","url":"https://example.com/","stamp":20,"deleted":false}]}"#;
    fn fixture() -> (Shared, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let mut library = Library::open(dir.path().join("Library.json")).unwrap();
        library
            .update("bookmark", "https://example.org/", "Desktop", false)
            .unwrap();
        (Arc::new(Mutex::new(library)), dir)
    }
    fn start(lib: &Shared) -> Pair {
        Pair::open(lib.clone(), Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST).unwrap()
    }
    fn connect(pair: &Pair, authorized: bool) -> StreamOwned<rustls::ClientConnection, TcpStream> {
        let parts = pair.info.split('|').collect::<Vec<_>>();
        let addr = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), parts[2].parse().unwrap());
        let mut roots = rustls::RootCertStore::empty();
        roots.add(pair.cert.clone()).unwrap();
        let cfg = Arc::new(
            rustls::ClientConfig::builder_with_provider(provider())
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        );
        let c = rustls::ClientConnection::new(cfg, Ipv4Addr::LOCALHOST.into()).unwrap();
        let s = TcpStream::connect(addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(4))).unwrap();
        s.set_write_timeout(Some(Duration::from_secs(4))).unwrap();
        let mut client = StreamOwned::new(c, s);
        let mut token = [0; 32];
        if authorized {
            for (i, b) in token.iter_mut().enumerate() {
                *b = u8::from_str_radix(&parts[4][i * 2..i * 2 + 2], 16).unwrap();
            }
        }
        client.write_all(&token).unwrap();
        client.flush().unwrap();
        client
    }
    fn send(pair: &Pair) -> (StreamOwned<rustls::ClientConnection, TcpStream>, Data) {
        let mut client = connect(pair, true);
        write_frame(&mut client, PHONE).unwrap();
        let d: Data = serde_json::from_slice(&read_frame(&mut client).unwrap()).unwrap();
        (client, d)
    }
    fn confirm(pair: Pair, mut client: StreamOwned<rustls::ClientConnection, TcpStream>) {
        client.write_all(&[1]).unwrap();
        client.flush().unwrap();
        assert_eq!(
            pair.done
                .recv_timeout(Duration::from_secs(4))
                .unwrap()
                .unwrap(),
            2
        );
    }
    #[test]
    fn rejects_invalid_and_incomplete_frames() {
        for bytes in [&[0xffu8; 4][..], &[0; 4], &[0, 0, 0], &[0, 0, 0, 3, 1, 2]] {
            assert!(read_frame(&mut &bytes[..]).is_err());
        }
        let mut buf = vec![];
        write_frame(&mut buf, &[5; 32]).unwrap();
        assert_eq!(read_frame(&mut buf.as_slice()).unwrap(), [5; 32]);
    }
    #[test]
    fn cancelled_while_queued_or_invalid_frame_never_changes_library() {
        let (lib, dir) = fixture();
        let old = lib.lock().unwrap().data.clone();
        let checked = Cell::new(false);
        assert!(merge_received(PHONE, &lib, || checked.replace(true)).is_err());
        assert!(checked.get());
        for invalid in [b"{" as &[u8],br#"{"version":2,"items":[]}"#,br#"{"version":1,"items":[{"kind":"tab","title":"x","url":"file:///","stamp":25,"deleted":false}]}"#] {
            assert!(merge_received(invalid,&lib,||false).is_err());
        }
        assert_eq!(old, lib.lock().unwrap().data);
        assert_eq!(
            old,
            Library::open(dir.path().join("Library.json")).unwrap().data
        );
    }
    #[test]
    fn closing_panel_interrupts_incomplete_authenticated_frame() {
        let (lib, _dir) = fixture();
        let pair = start(&lib);
        let mut client = connect(&pair, true);
        client.write_all(&[0, 0, 0, 50, b'{']).unwrap();
        client.flush().unwrap();
        drop(pair);
        let error = client.read_exact(&mut [0]).unwrap_err();
        assert!(!matches!(
            error.kind(),
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
        ));
        assert_eq!(lib.lock().unwrap().data.items.len(), 1);
    }
    #[test]
    fn unconfirmed_transfer_is_durable_and_retry_is_idempotent() {
        let (lib, dir) = fixture();
        let pair = start(&lib);
        let (client, d) = send(&pair);
        drop(client);
        assert!(pair
            .done
            .recv_timeout(Duration::from_secs(4))
            .unwrap()
            .is_err());
        assert_eq!(
            Library::open(dir.path().join("Library.json")).unwrap().data,
            d
        );
        let retry = start(&lib);
        let (client, again) = send(&retry);
        assert_eq!(d, again);
        confirm(retry, client);
    }
    #[test]
    fn sync_tls_roundtrip() {
        let (lib, dir) = fixture();
        let pair = start(&lib);
        let mut unauth = connect(&pair, false);
        assert!(unauth.read_exact(&mut [0u8; 1]).is_err());
        drop(unauth);
        let (client, d) = send(&pair);
        assert_eq!(d.items.len(), 2);
        confirm(pair, client);
        assert_eq!(
            Library::open(dir.path().join("Library.json")).unwrap().data,
            d
        );
    }
}

#[cfg(test)]
mod interop {
    use super::*;
    // Called only by scripts/AndroidTest.ps1 on its isolated local emulator.
    #[test]
    #[ignore = "requires the Sable Android test app on an isolated emulator"]
    fn android_bridge() {
        let folder = std::env::current_dir().unwrap().join("test-results");
        let path = folder.join(format!("bridge-{}.json", std::process::id()));
        let mut db = Library::open(path).unwrap();
        db.update(
            "bookmark",
            "https://example.org/windows",
            "PC · 書籤",
            false,
        )
        .unwrap();
        let lib = Arc::new(Mutex::new(db));
        let pair =
            Pair::open(lib.clone(), Ipv4Addr::LOCALHOST, Ipv4Addr::new(10, 0, 2, 2)).unwrap();
        let n = pair.qr.width();
        let mut matrix = String::new();
        for y in 0..n {
            for x in 0..n {
                matrix.push(if pair.qr[(x, y)] == qrcode::Color::Dark {
                    '1'
                } else {
                    '0'
                });
            }
        }
        std::fs::write(folder.join("pair-fixture.txt"), matrix).unwrap();
        let n = pair
            .done
            .recv_timeout(Duration::from_secs(45))
            .unwrap()
            .unwrap();
        assert!(n >= 2);
        assert!(lib
            .lock()
            .unwrap()
            .data
            .contains("tab", "https://example.org/android"));
        let _ = std::fs::write(folder.join("pair-fixture.txt"), "used");
    }
}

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
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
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
        std::thread::spawn(move || {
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
        });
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
        let remote: Data =
            serde_json::from_slice(&bytes).map_err(|_| "Phone sent an invalid library.")?;
        if closed() {
            return Err("Sync cancelled or expired.".into());
        }
        let (answer, count) = {
            let mut store = lib.lock().map_err(|_| "Library unavailable")?;
            let reply = store.merge(&remote)?;
            (
                reply,
                store.data.items.iter().filter(|i| !i.deleted).count(),
            )
        };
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
    use std::{net::SocketAddr, path::PathBuf};
    fn fixture() -> (Shared, PathBuf) {
        let path = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!(
                "sable-{:x}-{}.json",
                crate::model::now(),
                std::process::id()
            ));
        let mut library = Library::open(path.clone()).unwrap();
        library
            .update("bookmark", "https://example.org/", "Desktop", false)
            .unwrap();
        (Arc::new(Mutex::new(library)), path)
    }
    #[test]
    fn rejects_unbounded_frame() {
        assert!(read_frame(&mut [0xffu8; 4].as_slice()).is_err());
    }
    #[test]
    fn sync_tls_roundtrip() {
        let (lib, path) = fixture();
        let pair = Pair::open(lib.clone(), Ipv4Addr::LOCALHOST, Ipv4Addr::LOCALHOST).unwrap();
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
        let connect = || {
            let c = rustls::ClientConnection::new(cfg.clone(), Ipv4Addr::LOCALHOST.into()).unwrap();
            let s = TcpStream::connect(addr).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            StreamOwned::new(c, s)
        };
        let mut unauth = connect();
        unauth.write_all(&[0u8; 32]).unwrap();
        assert!(unauth.read_exact(&mut [0u8; 1]).is_err());
        drop(unauth);
        let mut client = connect();
        let token = (0..32)
            .map(|i| u8::from_str_radix(&parts[4][i * 2..i * 2 + 2], 16).unwrap())
            .collect::<Vec<_>>();
        client.write_all(&token).unwrap();
        write_frame(&mut client,br#"{"version":1,"items":[{"kind":"tab","title":"Android","url":"https://example.com/","stamp":20,"deleted":false}]}"#).unwrap();
        let d: Data = serde_json::from_slice(&read_frame(&mut client).unwrap()).unwrap();
        assert_eq!(d.items.len(), 2);
        client.write_all(&[1]).unwrap();
        client.flush().unwrap();
        assert_eq!(
            pair.done
                .recv_timeout(Duration::from_secs(4))
                .unwrap()
                .unwrap(),
            2
        );
        assert_eq!(Library::open(path.clone()).unwrap().data, d);
        let _ = std::fs::remove_file(path);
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

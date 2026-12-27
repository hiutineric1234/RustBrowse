//! Opt-in download of one published browser build. Only WebView2 handles extension data.
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    thread::JoinHandle,
    time::Duration,
};

pub const VERSION: &str = "2026.11.2";
// Release metadata is pinned so an unverified update cannot gain access to websites.
fn archive_url() -> String {
    format!("https://github.com/bitwarden/clients/releases/download/browser-v{VERSION}/bit-dist-edge-{VERSION}.zip")
}
pub fn folder(base: &Path) -> PathBuf {
    base.join("Extensions").join(format!("Bitwarden-{VERSION}"))
}
const DIGEST: &str = "9ee1fe1893e9e353d2d93c66e4c44f022134371212d5254f73ae17a4b6fb979b";
pub const SIZE: u64 = 35_381_309;
pub type Job = JoinHandle<Result<PathBuf, String>>;

pub fn download(base: PathBuf) -> io::Result<Job> {
    std::thread::Builder::new()
        .name("extension-download".into())
        .spawn(move || {
            let config = ureq::Agent::config_builder()
                .https_only(true)
                .tls_config(
                    ureq::tls::TlsConfig::builder()
                        .unversioned_rustls_crypto_provider(crate::pair::provider())
                        .build(),
                )
                .timeout_global(Some(Duration::from_secs(150)))
                .build();
            let agent: ureq::Agent = config.into();
            let mut response = agent
                .get(archive_url().as_str())
                .call()
                .map_err(|_| "Cannot reach the Bitwarden release on GitHub.")?;
            if response.status().as_u16() != 200 {
                return Err("Could not download the extension.".into());
            }
            prepare(&base, response.body_mut().as_reader()).map_err(|e| e.to_string())
        })
}

// Stream to an anonymous temporary file. Do not parse even the ZIP header before
// verifying the exact release. Publish the extracted folder in a single rename.
fn prepare(base: &Path, mut reader: impl Read) -> io::Result<PathBuf> {
    let mut file = tempfile::tempfile_in(base)?;
    let mut sha = Sha256::new();
    let mut buffer = [0u8; 32 * 1024];
    let mut count = 0;
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        if count > SIZE {
            return Err(io::Error::other("Unexpected Bitwarden download size."));
        }
        sha.update(&buffer[..n]);
        file.write_all(&buffer[..n])?;
    }
    if count != SIZE || format!("{:x}", sha.finalize()) != DIGEST {
        return Err(io::Error::other(
            "Bitwarden verification failed. Installation stopped.",
        ));
    }
    file.rewind()?;
    let mut zip = zip::ZipArchive::new(file)?;
    let root = base.join("Extensions");
    fs::create_dir_all(&root)?;
    let stage = tempfile::tempdir_in(&root)?;
    zip.extract(stage.path())?;
    let target = folder(base);
    if target.try_exists()? {
        if !same_tree(stage.path(), &target)? {
            return Err(io::Error::other(
                "The saved package differs from the official build. Installation stopped.",
            ));
        }
    } else {
        fs::rename(stage.path(), &target)?;
    }
    Ok(target)
}

// Reinstall with the same unpacked extension ID only if the old folder still
// matches. Never overwrite a user's files or follow directory junctions.
fn same_tree(expected: &Path, actual: &Path) -> io::Result<bool> {
    use std::os::windows::fs::MetadataExt;
    let info = actual.symlink_metadata()?;
    if info.file_attributes() & windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT.0
        != 0
    {
        return Ok(false);
    }
    if expected.is_dir() {
        if !info.is_dir() || fs::read_dir(expected)?.count() != fs::read_dir(actual)?.count() {
            return Ok(false);
        }
        for item in fs::read_dir(expected)? {
            let item = item?;
            if !same_tree(&item.path(), &actual.join(item.file_name()))? {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    if !info.is_file() || expected.metadata()?.len() != info.len() {
        return Ok(false);
    }
    let digest = |path: &Path| -> io::Result<_> {
        let mut h = Sha256::new();
        io::copy(&mut fs::File::open(path)?, &mut h)?;
        Ok(h.finalize())
    };
    Ok(digest(expected)? == digest(actual)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_incomplete_download_and_tampering() {
        let root = tempfile::tempdir().unwrap();
        assert!(prepare(root.path(), &b"not a release"[..]).is_err());
        assert!(!root.path().join("Extensions").exists());
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        for p in [a.path(), b.path()] {
            fs::write(p.join("file"), "abc").unwrap();
        }
        assert!(same_tree(a.path(), b.path()).unwrap());
        fs::write(b.path().join("file"), "xyz").unwrap();
        assert!(!same_tree(a.path(), b.path()).unwrap());
    }
}

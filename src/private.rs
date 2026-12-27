//! Each private window owns a newly created directory. The runtime also has
//! to confirm a real InPrivate controller before we allow any navigation.
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

pub struct Scratch(PathBuf);
impl Scratch {
    pub fn new(parent: &Path) -> Result<Self, String> {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let parent = parent.canonicalize().map_err(|e| e.to_string())?;
        let mut id = [0u8; 16];
        getrandom::fill(&mut id).map_err(|e| e.to_string())?;
        let path = parent.join(format!("incognito-{:032x}", u128::from_le_bytes(id)));
        fs::create_dir(&path).map_err(|e| e.to_string())?;
        Ok(Self(path))
    }
    pub fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        // WebView2 releases the last profile locks asynchronously. Only retry
        // the directory created by this process, never an existing profile.
        for _ in 0..50 {
            if self.0.canonicalize().as_ref().ok() != Some(&self.0) {
                break;
            }
            if fs::remove_dir_all(&self.0).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
pub fn launch() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe)
        .arg("--incognito")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ephemeral_directory_cannot_reuse_the_regular_session() {
        let root = std::env::current_dir().unwrap().join("target");
        let profile = Scratch::new(&root).unwrap();
        let normal = profile.path().join("Session.json");
        fs::write(&normal, "preserve").unwrap();
        let dir;
        {
            let p = Scratch::new(profile.path()).unwrap();
            dir = p.path().to_owned();
            assert_ne!(dir, profile.path());
            fs::write(dir.join("fixture"), "private").unwrap();
        }
        assert!(!dir.exists());
        assert_eq!(fs::read_to_string(normal).unwrap(), "preserve");
    }
}

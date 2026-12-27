//! Opt-in upgrade check. No window, network, recovery replay or profile writes.
use crate::{model, player, session, transfer};
use std::{env, path::Path};

fn check(root: &Path) -> Result<(), &'static str> {
    if ![
        "Session.json",
        "Imported.json",
        "Preferences.json",
        "Library.json",
        "Play.json",
    ]
    .iter()
    .any(|name| root.join(name).is_file())
    {
        return Err("No Sable data files in this directory.");
    }
    model::Prefs::read(&root.join("Preferences.json")).map_err(|_| "Cannot read settings")?;
    model::read_options::<player::Options>(&root.join("Play.json"))
        .map_err(|_| "Cannot read Play settings")?;
    let session = session::Session::read(&root.join("Session.json"))
        .map_err(|_| "Cannot read tab session")?;
    let library =
        model::Library::open(root.join("Library.json")).map_err(|_| "Cannot read library")?;
    let mut archive = transfer::Archive::default();
    archive
        .load(root)
        .map_err(|_| "Cannot read imported links")?;
    println!("Read-only profile check passed. {} tabs, {} groups, {} saved pages, {} bookmarks, {} imported records.",
        session.open.len(), session.saved.len(),session.saved.iter().map(|s|s.tabs.len()).sum::<usize>(),
        library.data.active("bookmark").len(),archive.items.len());
    if root.join(session::PENDING).exists() {
        println!(
            "An import journal is present. This check leaves recovery to the next normal launch."
        );
    }
    Ok(())
}

#[test]
#[ignore = "supply a profile folder explicitly with scripts/Test.ps1 -ProfilePath"]
fn read_existing_profile() -> Result<(), &'static str> {
    let path = env::var_os("SABLE_CHECK_PROFILE").ok_or("Missing explicit profile")?;
    check(Path::new(&path))
}

#[test]
fn review_preserves_unknown_files_and_does_not_replay_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert!(check(root).is_err());
    std::fs::write(root.join("Preferences.json"), b"{}").unwrap();
    std::fs::write(root.join(session::PENDING), b"unreadable").unwrap();
    check(root).unwrap();
    assert_eq!(
        std::fs::read(root.join(session::PENDING)).unwrap(),
        b"unreadable"
    );
    assert_eq!(std::fs::read_dir(root).unwrap().count(), 2);
    std::fs::write(root.join("Session.json"), b"{unfinished").unwrap();
    assert!(check(root).is_err());
    assert_eq!(
        std::fs::read(root.join("Session.json")).unwrap(),
        b"{unfinished"
    );
}

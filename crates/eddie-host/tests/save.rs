use eddie_core::commands::Fault;
use eddie_host::atomic::{replace, replace_with, Persistence};
use std::{
    fs::{self, File},
    io,
    os::unix::fs::PermissionsExt,
    process::Command,
};
use tempfile::tempdir;
struct Full;
impl Persistence for Full {
    fn write(&self, _: &mut File, _: &[u8]) -> io::Result<()> {
        Err(io::Error::from_raw_os_error(libc::ENOSPC))
    }
}
struct Interrupt;
impl Persistence for Interrupt {
    fn swapped(&self) -> io::Result<()> {
        std::process::exit(87)
    }
}

#[test]
fn ws5_disk_full_permission_loss_and_deletion_leave_the_current_file_alone() {
    let d = tempdir().unwrap();
    let dir = File::open(d.path()).unwrap();
    let path = d.path().join("a");
    fs::write(&path, b"base").unwrap();
    let write = || replace(&dir, "a", Some(b"base"), b"ours", || Ok(()));
    assert_eq!(
        replace_with(&dir, "a", Some(b"base"), b"ours", || Ok(()), &Full),
        Err(Fault::Incomplete)
    );
    assert_eq!(fs::read(&path).unwrap(), b"base");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444)).unwrap();
    assert_eq!(write(), Err(Fault::Denied));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&path, "theirs").unwrap();
    assert_eq!(write(), Err(Fault::Changed));
    assert_eq!(fs::read(&path).unwrap(), b"theirs");
    fs::remove_file(&path).unwrap();
    assert_eq!(write(), Err(Fault::Missing));
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
}
#[test]
fn ws5_writer_after_last_preflight_is_detected_by_displaced_bytes() {
    let d = tempdir().unwrap();
    let dir = File::open(d.path()).unwrap();
    let path = d.path().join("a");
    fs::write(&path, b"base").unwrap();
    let result = replace(&dir, "a", Some(b"base"), b"ours", || {
        fs::write(&path, "external").unwrap();
        Ok(())
    });
    assert_eq!(result, Err(Fault::Changed));
    assert_eq!(fs::read(&path).unwrap(), b"external");
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);
}
#[test]
fn ws5_interruption_retains_both_complete_versions() {
    if std::env::var_os("EDDIE_TEST_SWAP_CHILD").is_some() {
        let dir = File::open(".").unwrap();
        replace_with(
            &dir,
            "synthetic",
            Some(b"base"),
            b"current",
            || Ok(()),
            &Interrupt,
        )
        .unwrap();
        panic!("did not interrupt")
    }
    let d = tempdir().unwrap();
    fs::write(d.path().join("synthetic"), b"base").unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "ws5_interruption_retains_both_complete_versions"])
        .current_dir(d.path())
        .env("EDDIE_TEST_SWAP_CHILD", "1")
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(87));
    assert_eq!(fs::read(d.path().join("synthetic")).unwrap(), b"current");
    let mut originals = fs::read_dir(d.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(".eddie-"));
    assert_eq!(fs::read(originals.next().unwrap().path()).unwrap(), b"base");
    assert!(originals.next().is_none());
}

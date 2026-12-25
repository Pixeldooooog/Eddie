use super::*;
use std::os::unix::fs::symlink;

#[test]
fn ws1_reads_only_bounded_regular_files_without_following_links() {
    let root = std::env::temp_dir().join(format!("eddie-trial-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let source = root.join("api/orders/handler.go");
    fs::create_dir_all(source.parent().unwrap()).unwrap();
    fs::write(&source, "订单🍎\r\n").unwrap();
    let dir = File::open(&root).unwrap();
    let read = || read_entry(&dir, "api/orders/handler.go");
    assert_eq!(read(), Ok(Some("订单🍎\r\n".to_owned())));
    for bytes in [vec![0], vec![0xff], vec![b'x'; 65537], vec![b'\n'; 513]] {
        fs::write(&source, bytes).unwrap();
        assert!(read().is_err());
    }
    let other = root.join("other");
    fs::write(&other, "no").unwrap();
    fs::remove_file(&source).unwrap();
    assert_eq!(read(), Ok(None));
    fs::hard_link(&other, &source).unwrap();
    assert!(read().is_err());
    fs::remove_file(&source).unwrap();
    symlink(&other, &source).unwrap();
    assert!(read().is_err());
    fs::remove_file(&source).unwrap();
    fs::remove_dir(source.parent().unwrap()).unwrap();
    symlink(&root, source.parent().unwrap()).unwrap();
    fs::write(root.join("handler.go"), "blocked").unwrap();
    assert!(read().is_err());
    assert!(!FILES
        .iter()
        .any(|p| p.starts_with('.') || p.starts_with("links/") || p.contains("..")));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn ws4_rejects_a_replaced_shop_even_when_the_name_is_the_same() {
    let base = std::env::temp_dir().join(format!("eddie-root-{}", std::process::id()));
    fs::create_dir(&base).unwrap();
    let root = base.join("shop");
    fs::create_dir(&root).unwrap();
    let trial = Trial {
        directory: File::open(&root).unwrap(),
        root: root.clone(),
        history: History {
            head: String::new(),
            index: String::new(),
        },
    };
    assert!(trial.check_root().is_ok());
    fs::rename(&root, base.join("old")).unwrap();
    fs::create_dir(&root).unwrap();
    assert!(trial.check_root().is_err());
    fs::remove_dir_all(base).unwrap();
}

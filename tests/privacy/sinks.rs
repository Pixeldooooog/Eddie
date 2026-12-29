use eddie_host::{
    changes, documents::Documents, files::operations::Operations, lifecycle::Sessions,
    process::capture,
};
use serde_json::json;
use std::{fs, process::Command, time::Duration};
#[test]
fn canary_stays_out_of_archived_text_errors_and_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("project");
    fs::create_dir(&root).unwrap();
    let secret = "API_KEY=EDDIE_FAKE_1001";
    fs::write(root.join("demo.ts"), secret).unwrap();
    let s = Sessions::new(dir.path().join("state"));
    let ticket = s
        .open("w", 0, vec![root], false)
        .unwrap()
        .roots
        .remove(0)
        .ticket;
    s.trust("w", &ticket, true).unwrap();
    let archive = dir.path().join("archive");
    let response = changes::Service::new(archive.clone())
        .run(
            &s,
            "w",
            &Documents::default(),
            &Operations::new(dir.path().join("trash")),
            serde_json::from_value(
                json!({"ticket":ticket,"query":{"action":"begin","open":["demo.ts"]}}),
            )
            .unwrap(),
        )
        .unwrap();
    assert!(!response.to_string().contains(secret));
    let files = fs::read_dir(archive).unwrap().collect::<Vec<_>>();
    assert_eq!(files.len(), 1);
    let bytes = fs::read_to_string(files[0].as_ref().unwrap().path()).unwrap();
    assert!(!bytes.contains(secret));
    let mut cmd = Command::new("/bin/cat");
    cmd.env_clear();
    let error = capture(&mut cmd, Some(secret.as_bytes()), 3, Duration::from_secs(1))
        .err()
        .unwrap();
    assert!(!format!("{cmd:?} {error:?}").contains(secret));
}

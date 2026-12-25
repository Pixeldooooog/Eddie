use eddie_core::{
    commands::Fault,
    trust::{authorize, relative},
    workspace::{Access, Workspace},
};

fn sample() -> Workspace {
    serde_json::from_str(include_str!("../../../contracts/workspace/example.json")).unwrap()
}

#[test]
fn ws1_caller_event_and_ticket_must_all_match() {
    let state = sample();
    let valid = &state.roots[0].ticket;
    assert!(authorize(&state, "main", valid, Access::Browse).is_ok());
    assert_eq!(
        authorize(&state, "secondary", valid, Access::Browse).err(),
        Some(Fault::Expired)
    );
    for i in 0..6 {
        let mut t = valid.clone();
        match i {
            0 => t.window.push('2'),
            1 => t.generation -= 1,
            2 => t.workspace.clear(),
            3 => t.root.clear(),
            4 => t.token.push('x'),
            _ => t.version = 0,
        }
        assert_eq!(
            authorize(&state, "main", &t, Access::Edit).err(),
            Some(Fault::Expired)
        );
    }
    let mut closed = sample();
    closed.generation += 1;
    assert_eq!(
        authorize(&closed, "main", valid, Access::Browse).err(),
        Some(Fault::Expired)
    );
}

#[test]
fn ws7_untrusted_project_cannot_spawn_or_write_its_rules() {
    let mut state = sample();
    let ticket = state.roots[0].ticket.clone();
    for action in [Access::Edit, Access::Execute] {
        assert_eq!(
            authorize(&state, "main", &ticket, action).err(),
            Some(Fault::Untrusted)
        );
    }
    state.roots[0].trusted = true;
    assert!(authorize(&state, "main", &ticket, Access::Execute).is_ok());
    state.roots[0].single_file = true;
    assert_eq!(
        authorize(&state, "main", &ticket, Access::Execute).err(),
        Some(Fault::Forbidden)
    );
}

#[test]
fn ws1_relative_paths_have_no_implicit_resolution() {
    for path in [
        "..",
        ".",
        "a/..",
        "/b",
        "~",
        "~/a",
        "a/./b",
        "a//b",
        "a/",
        "C:/bin",
        "c:\\b",
        "a\0b",
        "a\nb",
        "a\u{1b}[31m",
        "a\u{202e}b",
        "",
    ] {
        assert_eq!(relative(path, false), Err(Fault::InvalidPath), "{path:?}");
    }
    assert_eq!(relative("", true), Ok(()));
    for path in [
        "中文/🐕.rs",
        ".gitignore",
        "--help",
        "100%/.../x.txt",
        "a b/c:d",
    ] {
        assert!(relative(path, false).is_ok());
    }
}

use eddie_core::{
    changes::{Kind, Origin},
    review::{classify, Observation, State::*},
};

#[test]
fn rv2_existing_edits_and_untracked_files_have_their_own_starting_bytes() {
    let mut observation = Observation {
        earlier: true,
        ..Observation::default()
    };
    for start in ["dirty", "untracked", "staged"] {
        let unchanged = classify(Text(start), Text(start), observation).unwrap();
        assert_eq!(unchanged.origin, Origin::Earlier);
        assert!(!unchanged.reversible());
        let changed = classify(Text(start), Text("new"), observation).unwrap();
        assert_eq!(changed.origin, Origin::During);
        assert!(changed.reversible());
    }
    observation.index_change = true;
    let staged = classify(Text("same"), Text("same"), observation).unwrap();
    assert_eq!(staged.origin, Origin::During);
    assert!(!staged.reversible());
    let new = classify(Absent, Text("new"), Observation::default()).unwrap();
    assert_eq!(new.kind, Kind::Added);
    assert!(!new.reversible());
}
#[test]
fn rv1_rename_conflict_and_deletion_are_not_text_replacements() {
    let changed = classify(Text("x"), Absent, Observation::default()).unwrap();
    assert_eq!(changed.kind, Kind::Deleted);
    assert!(changed.reversible());
    let renamed = classify(
        Text("x"),
        Text("x"),
        Observation {
            renamed: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(renamed.kind, Kind::Renamed);
    assert!(!renamed.reversible());
    let conflict = classify(
        Text("x"),
        Text("y"),
        Observation {
            conflict: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(conflict.kind, Kind::Conflict);
    assert!(!conflict.reversible());
}
#[test]
fn rv2_only_open_non_git_files_with_a_known_preimage_can_be_undone() {
    assert!(classify(Text("same"), Text("same"), Observation::default()).is_none());
    assert!(classify(Text("x"), Text("y"), Observation::default())
        .unwrap()
        .reversible());
    for (a, b, flags) in [
        (Unknown, Text("y"), Observation::default()),
        (Text("x"), Unknown, Default::default()),
        (Binary, Text("y"), Default::default()),
        (Absent, Binary, Default::default()),
        (
            Text("x"),
            Text("y"),
            Observation {
                ambiguous: true,
                ..Default::default()
            },
        ),
    ] {
        let change = classify(a, b, flags).unwrap();
        assert_eq!(change.origin, Origin::Unknown);
        assert!(!change.reversible());
    }
}

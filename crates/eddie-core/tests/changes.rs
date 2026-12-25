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

use eddie_core::review::diff::{hunks, select};
#[test]
fn rv1_undo_only_b_preserves_preexisting_a_later_c_and_exact_terminators() {
    let a = "A 已有\r\nB\r锚点\nC";
    let b = "A 已有\r\nB 改动\r锚点\nC 之后改了";
    let changes = hunks(a, b).unwrap();
    assert_eq!(changes.len(), 2);
    assert_eq!(
        select(b, &changes, &[0], true).unwrap(),
        "A 已有\r\nB\r锚点\nC 之后改了"
    );
    assert!(select("A 已有\r\nchanged\r锚点\nC", &changes, &[0], true).is_err());
    assert!(select(b, &changes, &[0, 0], true).is_err());
    assert!(select(b, &changes, &[2], true).is_err());
}
#[test]
fn rv1_diff_reconstructs_either_side_with_repeats_and_large_ranges() {
    let cases = [
        "",
        "x",
        "a\n",
        "a\na\n",
        "a\nb\nc\n",
        "b\nb\na\nc\n",
        "🍎\r\n末尾",
        "a\rb\n",
        "a\r\nb\r",
        "x\n\n",
    ];
    let both = |a: &str, b: &str| {
        let changes = hunks(a, b).unwrap();
        if a == b {
            assert!(changes.is_empty());
            return;
        }
        let all = (0..changes.len()).collect::<Vec<_>>();
        assert_eq!(select(a, &changes, &all, false).unwrap(), b);
        assert_eq!(select(b, &changes, &all, true).unwrap(), a);
    };
    for a in cases {
        for b in cases {
            both(a, b)
        }
    }
    let a = (0..4000).map(|i| format!("line {i}\n")).collect::<String>();
    let b = a
        .replace("line 0\n", "extra\nfirst\n")
        .replace("line 3999\n", "last");
    assert_eq!(hunks(&a, &b).unwrap().len(), 2);
    both(&a, &b);
}

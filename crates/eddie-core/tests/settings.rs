use eddie_core::{
    catalog::{change, resolve, search, Definition, Layers, Scope, Settings},
    commands::Fault,
    otto::{Binding, Focus, Suggestion},
};
use serde_json::json;
fn settings(value: i64) -> Settings {
    Settings::from_iter([("editor.tabSize".into(), json!(value))])
}
#[test]
fn ot1_ambiguous_font_keeps_both_targets_until_focus_or_keyword() {
    assert_eq!(
        search("字体在哪调", Focus::Other),
        ["editor.fontSize", "terminal.fontSize"]
    );
    assert_eq!(search("字体在哪调", Focus::Editor), ["editor.fontSize"]);
    assert_eq!(search("调一下字号", Focus::Terminal), ["terminal.fontSize"]);
    assert_eq!(search("终端的字体", Focus::Editor), ["terminal.fontSize"]);
    assert_eq!(
        search("字体弄舒服点", Focus::Editor),
        ["editor.fontSize", "editor.lineHeight", "editor.fontFamily"]
    );
    assert_eq!(
        search("每次保存帮我格式化", Focus::Other),
        ["editor.formatOnSave"]
    );
    assert_eq!(search("editor.tabSize", Focus::Other), ["editor.tabSize"]);
    assert!(search("隐藏的密钥令牌", Focus::Other).is_empty());
}
#[test]
fn ot3_precedence_and_reset_inherit_newly_changed_user_value() {
    let mut layers: Layers = vec![
        (Scope::User, settings(2)),
        (Scope::Project, settings(3)),
        (Scope::Local, settings(4)),
    ];
    let effective = |v: &Layers| {
        resolve(Definition::get("editor.tabSize").unwrap(), v)
            .unwrap()
            .effective
    };
    assert_eq!(effective(&layers).scope, Scope::Local);
    change(&mut layers[1].1, "editor.tabSize", &Some(json!(8)));
    assert_eq!(effective(&layers).value, 4);
    change(&mut layers[2].1, "editor.tabSize", &None);
    assert_eq!(effective(&layers).value, 8);
    change(&mut layers[0].1, "editor.tabSize", &Some(json!(6)));
    change(&mut layers[1].1, "editor.tabSize", &None);
    assert_eq!(effective(&layers).value, 6);
}
#[test]
fn ot2_binding_rejects_repeat_changed_scope_edit_and_undo_conflict() {
    let binding = Binding {
        window: "main".into(),
        root: Some("first".into()),
        scope: Scope::Project,
        generation: 1,
        key: "editor.tabSize".into(),
    };
    let mut approval = Some(binding.clone());
    for other in [
        Binding {
            scope: Scope::User,
            ..binding.clone()
        },
        Binding {
            generation: 2,
            ..binding.clone()
        },
        Binding {
            window: "other".into(),
            ..binding.clone()
        },
        Binding {
            root: Some("second".into()),
            ..binding.clone()
        },
    ] {
        assert_eq!(
            Binding::consume(&mut approval, &other, None, None),
            Err(Fault::Stale)
        );
    }
    Binding::consume(&mut approval, &binding, None, None).unwrap();
    assert_eq!(
        Binding::consume(&mut approval, &binding, None, None),
        Err(Fault::Stale)
    );
    let mut undo = Some(binding.clone());
    assert_eq!(
        Binding::consume(&mut undo, &binding, Some(&json!(4)), Some(&json!(8))),
        Err(Fault::Stale)
    );
    assert!(undo.is_none());
    let wrong = Suggestion::Preview {
        key: "terminal.fontSize".into(),
        scope: Scope::Project,
        value: json!(18),
    };
    assert_eq!(wrong.validate(false, true), Err(Fault::Forbidden));
}

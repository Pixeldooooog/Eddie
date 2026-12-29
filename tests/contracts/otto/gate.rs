//! OT-1..4. Test the same one-turn boundary used by the optional model process.
use eddie_core::{
    commands::Fault,
    otto::{Gate, Response, Suggestion},
};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
fn proposal(raw: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"version":1,"request":"fixture","suggestion":raw})).unwrap()
}
fn gate(at: Instant) -> Gate {
    Gate::new(
        "fixture".into(),
        at + Duration::from_secs(1),
        true,
        true,
        false,
    )
}
#[test]
fn ot1_unknown_or_overpowered_suggestions_never_become_navigation() {
    let at = Instant::now();
    for raw in [
        json!({"id":"shell.run","args":"anything"}),
        json!({"id":"commands.apply","token":"invented"}),
        json!({"id":"commands.undo","token":"invented"}),
        json!({"id":"services.restart","pid":1}),
        json!({"id":"settings.open","key":"editor.wrap","page":"../internal"}),
        json!({"id":"settings.open","key":"model.api_key"}),
        json!({"id":"settings.preview","scope":"user","key":"editor.wrap","value":true}),
        json!({"id":"layout.preview","position":"right"}),
        json!({"id":"commands.search","query":"run && open https://example.invalid"}),
        json!({"id":"language.inspect","language":"../../outside"}),
        json!({"id":"editor.reveal","path":"ungranted"}),
    ] {
        assert!(gate(at).accept(&proposal(raw), at).is_err());
    }
    assert!(serde_json::from_value::<Response>(
        json!({"version":1,"origin":"otto","suggestions":[],"tools":[]})
    )
    .is_err());
}
#[test]
fn ot2_expiry_cancellation_misdirected_reply_and_duplicate_are_terminal() {
    let at = Instant::now();
    let good = proposal(json!({"id":"settings.open","key":"editor.fontSize"}));
    let mut g = gate(at);
    assert!(matches!(g.accept(&good, at), Ok(Suggestion::Open { .. })));
    assert_eq!(g.accept(&good, at), Err(Fault::Stale));
    let mut g = gate(at);
    assert_eq!(
        g.accept(&good, at + Duration::from_secs(2)),
        Err(Fault::Timeout)
    );
    g = gate(at);
    g.cancel();
    assert_eq!(g.accept(&good, at), Err(Fault::Cancelled));
    let stale = String::from_utf8(good.clone())
        .unwrap()
        .replace("fixture", "other");
    assert_eq!(gate(at).accept(stale.as_bytes(), at), Err(Fault::Stale));
    assert_eq!(gate(at).accept(&[0u8; 16385], at), Err(Fault::Limit));
    assert!(gate(at).accept(&[good.clone(), good].concat(), at).is_err());
}
#[test]
fn ot2_explicit_preview_is_still_not_permission_to_write() {
    let at = Instant::now();
    let preview = proposal(
        json!({"id":"settings.preview","key":"editor.wrap","scope":"project","value":false}),
    );
    let mut read_only = Gate::new(
        "fixture".into(),
        at + Duration::from_secs(1),
        false,
        false,
        true,
    );
    assert_eq!(read_only.accept(&preview, at), Err(Fault::Untrusted));
    let mut allowed = Gate::new(
        "fixture".into(),
        at + Duration::from_secs(1),
        false,
        true,
        true,
    );
    assert!(matches!(
        allowed.accept(&preview, at),
        Ok(Suggestion::Preview { .. })
    ));
    assert!(gate(at)
        .accept(
            &proposal(json!({"id":"services.inspect","command":"kill"})),
            at
        )
        .is_err());
}

use eddie_core::{commands::Fault, workspace::Workspace};
#[test]
fn ws1_cross_language_envelope() {
    let value: serde_json::Value =
        serde_json::from_str(include_str!("../../../contracts/workspace/example.json")).unwrap();
    let received: Workspace = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(received).unwrap(), value);
    let mut invalid = value;
    invalid["roots"][0]["ticket"]["admin"] = true.into();
    assert!(serde_json::from_value::<Workspace>(invalid).is_err());
    assert_eq!(
        serde_json::to_value(Fault::Expired).unwrap(),
        "workspace.expired"
    );
}

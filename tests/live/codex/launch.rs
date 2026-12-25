use super::*;

#[test]
fn ag4_codex_preserves_sandbox_and_cwd_filter_on_resume() {
    let options = ["--sandbox", "read-only", "--ask-for-approval", "on-request"];
    assert_eq!(Provider::Codex.args(false), options);
    let mut continued = vec!["resume", "--last"];
    continued.extend_from_slice(&options);
    assert_eq!(Provider::Codex.args(true), continued);
    assert!(serde_json::from_str::<Provider>("\"untrusted\"").is_err());
}

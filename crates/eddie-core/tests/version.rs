#[test]
fn exposes_the_native_package_version_to_consumers() {
    assert_eq!(eddie_core::VERSION, env!("CARGO_PKG_VERSION"));
}

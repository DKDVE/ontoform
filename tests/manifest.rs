//! Tests that read `Cargo.toml` itself. Needs no feature.

/// Spec 04, AC8: `mcp` is in the default feature set.
#[test]
fn mcp_in_default_features() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let text = std::fs::read_to_string(path).expect("read Cargo.toml");
    let manifest: toml::Table = toml::from_str(&text).expect("Cargo.toml parses");
    let default = manifest["features"]["default"]
        .as_array()
        .expect("features.default is an array");
    assert!(
        default.iter().any(|f| f.as_str() == Some("mcp")),
        "features.default is {default:?}"
    );
}

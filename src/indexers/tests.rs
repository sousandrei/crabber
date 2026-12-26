use super::*;

#[test]
fn encrypted_settings_are_bound_to_the_source() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let key = dir.path().join("key");
    let source: Source = serde_json::from_str(r#"{"kind":"nzbgeek","key":"demo-only"}"#)?;
    let blob = secret::seal(&key, "one", &source)?;
    assert!(!blob.windows(9).any(|s| s == b"demo-only"));
    assert!(secret::open(&key, "two", blob.clone()).is_err());
    assert_eq!(secret::open(&key, "one", blob)?.key, source.key);
    Ok(())
}

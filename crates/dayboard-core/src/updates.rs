use semver::Version;

#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct UpdateStatus {
    pub latest: String,
    pub available: bool,
}

pub fn compare(installed: &str, tag: &str) -> Option<UpdateStatus> {
    let current = Version::parse(installed).ok()?;
    let latest = Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()?;
    if !latest.pre.is_empty() {
        return None;
    }
    Some(UpdateStatus {
        latest: latest.to_string(),
        available: latest.cmp_precedence(&current).is_gt(),
    })
}

#[test]
fn checks_stable_versions_numerically() {
    assert!(compare("0.2.0", "v0.10.0").unwrap().available);
    assert!(!compare("0.2.0", "v0.2.0").unwrap().available);
    assert!(!compare("0.2.0", "0.1.9").unwrap().available);
    assert!(compare("0.2.0", "v1.0.0-beta").is_none());
    assert!(compare("0.2.0", "unknown").is_none());
}

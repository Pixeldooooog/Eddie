//! Privacy-safe export. No free text, process identifiers, provider names or file fields.
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Report {
    pub version: u8,
    pub processes: u32,
    pub missing: u32,
    pub host_physical: Option<u64>,
    pub language_services: u32,
    pub busy: u32,
}
impl Report {
    pub fn valid(&self) -> bool {
        self.version == 1
            && self.processes > 0
            && self.processes <= 512
            && self.missing <= self.processes
            && self.language_services <= 4
            && self.busy <= self.processes
            && self
                .host_physical
                .is_none_or(|n| n > 0 && n <= 9_007_199_254_740_991)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approved_fields_only() {
        let v: Report = serde_json::from_str(include_str!("example.json")).unwrap();
        assert!(v.valid());
        let mut untrusted = serde_json::to_value(v).unwrap();
        untrusted["argv"] = "fake secret".into();
        assert!(serde_json::from_value::<Report>(untrusted).is_err());
    }
}

//! OT-1..4. A model may suggest one known page or preview. Only the UI owns
//! confirmations, undo tokens and service leases.
mod gate;
use crate::{
    catalog::{Definition, Scope, Source},
    commands::{Effect, Fault, Result},
};
pub use gate::Gate;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::LazyLock;
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, Copy, Clone)]
#[serde(rename_all = "camelCase")]
pub enum Page {
    Settings,
    Terminal,
    Commands,
    Recent,
    Tree,
    Languages,
    Resources,
}
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, Copy, Clone)]
#[serde(rename_all = "camelCase")]
pub enum Visibility {
    All,
    Document,
    User,
}
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, Copy, Clone)]
#[serde(rename_all = "camelCase")]
pub enum Focus {
    Editor,
    Terminal,
    Other,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub id: String,
    pub title: String,
    pub aliases: String,
    pub input: String,
    pub page: Page,
    pub visibility: Visibility,
    pub data: String,
    pub result: String,
    pub reversible: bool,
    pub effect: Effect,
}
pub static REGISTRY: LazyLock<Vec<Metadata>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("registry.json")).expect("checked Otto registry")
});
pub fn visible(id: &str, document: bool) -> Result<&'static Metadata> {
    let meta = REGISTRY.iter().find(|m| m.id == id).ok_or(Fault::Unknown)?;
    if meta.visibility == Visibility::User || meta.visibility == Visibility::Document && !document {
        return Err(Fault::Forbidden);
    }
    Ok(meta)
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields, tag = "id")]
pub enum Suggestion {
    #[serde(rename = "settings.search")]
    Search { query: String },
    #[serde(rename = "settings.open")]
    Open { key: String },
    #[serde(rename = "settings.inspect")]
    Inspect { key: String },
    #[serde(rename = "settings.preview")]
    Preview {
        key: String,
        scope: Scope,
        value: Value,
    },
    #[serde(rename = "layout.preview")]
    Layout { position: String },
    #[serde(rename = "commands.search")]
    Commands { query: String },
    #[serde(rename = "workspace.recent")]
    Recent { query: String },
    #[serde(rename = "editor.reveal")]
    Reveal {},
    #[serde(rename = "language.inspect")]
    Language { language: String },
    #[serde(rename = "services.inspect")]
    Services {},
}
impl Suggestion {
    pub fn id(&self) -> &'static str {
        match self {
            Self::Search { .. } => "settings.search",
            Self::Open { .. } => "settings.open",
            Self::Inspect { .. } => "settings.inspect",
            Self::Preview { .. } => "settings.preview",
            Self::Layout { .. } => "layout.preview",
            Self::Commands { .. } => "commands.search",
            Self::Recent { .. } => "workspace.recent",
            Self::Reveal {} => "editor.reveal",
            Self::Language { .. } => "language.inspect",
            Self::Services {} => "services.inspect",
        }
    }
    pub fn validate(&self, document: bool, project: bool) -> Result<Page> {
        let meta = visible(self.id(), document)?;
        match self {
            Self::Open { key } | Self::Inspect { key } => {
                Definition::get(key)?;
            }
            Self::Preview { key, scope, value } => {
                scope.filename()?;
                if *scope != Scope::User && !project {
                    return Err(Fault::Untrusted);
                }
                Definition::get(key)?.check(*scope, (!value.is_null()).then_some(value))?;
            }
            Self::Layout { position } if !matches!(position.as_str(), "right" | "bottom") => {
                return Err(Fault::Invalid)
            }
            Self::Language { language }
                if language.len() > 64
                    || !language
                        .chars()
                        .all(|c| c.is_alphanumeric() || matches!(c, '+' | '-' | '#' | '.')) =>
            {
                return Err(Fault::Invalid)
            }
            Self::Search { query } | Self::Commands { query } | Self::Recent { query }
                if query.len() > 180 || query.chars().any(char::is_control) =>
            {
                return Err(Fault::Invalid)
            }
            _ => (),
        }
        Ok(meta.page)
    }
}
#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub window: String,
    pub generation: u32,
    pub root: Option<String>,
    pub key: String,
    pub scope: Scope,
}
impl Binding {
    /// Misaddressed requests do not consume another window's approval. A genuine
    /// confirmation attempt consumes it even if the selected key was edited meanwhile.
    pub fn consume(
        slot: &mut Option<Self>,
        current: &Self,
        expected: Option<&Value>,
        observed: Option<&Value>,
    ) -> Result<()> {
        if slot.as_ref() != Some(current) {
            return Err(Fault::Stale);
        }
        slot.take();
        if expected != observed {
            return Err(Fault::Stale);
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub version: u8,
    pub token: String,
    pub scope: Scope,
    pub key: String,
    pub file: String,
    pub previous: Option<Value>,
    pub next: Option<Value>,
    pub before: Source,
    pub after: Source,
    pub seconds: u32,
    pub restart: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub version: u8,
    pub suggestions: Vec<Suggestion>,
    pub origin: Origin,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    Local,
    Otto,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ot1_every_setting_anchor_is_registered() {
        let sample: Response = serde_json::from_str(include_str!("example.json")).unwrap();
        assert_eq!(
            sample.suggestions[0].validate(true, false),
            Ok(Page::Settings)
        );
        let mut names = std::collections::HashSet::new();
        for item in REGISTRY.iter() {
            assert!(names.insert(&item.id));
            if matches!(item.effect, Effect::Apply | Effect::Undo) {
                assert_eq!(item.visibility, Visibility::User);
            }
        }
        for item in crate::catalog::catalog() {
            let link = Suggestion::Open {
                key: item.key.into(),
            };
            assert_eq!(link.validate(false, false), Ok(Page::Settings));
        }
    }
}

use crate::commands::{Fault, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

mod search;
pub use search::search;

pub type Settings = Map<String, Value>;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Default,
    User,
    Project,
    Local,
    Environment,
    Argument,
}
impl Scope {
    pub fn filename(self) -> Result<&'static str> {
        match self {
            Self::User => Ok("~/.eddie/settings.json"),
            Self::Project => Ok(".eddie/settings.json"),
            Self::Local => Ok(".eddie/settings.local.json"),
            _ => Err(Fault::Forbidden),
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Kind {
    Toggle,
    Choice { choices: &'static [&'static str] },
    Number { min: i64, max: i64 },
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Definition {
    pub key: &'static str,
    pub title: &'static str,
    pub aliases: &'static str,
    #[serde(flatten)]
    pub kind: Kind,
    pub default: Value,
    pub scopes: &'static [Scope],
    pub restart: bool,
}
const ALL: &[Scope] = &[Scope::User, Scope::Project, Scope::Local];
const USER: &[Scope] = &[Scope::User];

pub fn catalog() -> Vec<Definition> {
    use Kind::*;
    let item = |key, title, aliases, kind, default, scopes| Definition {
        key,
        title,
        aliases,
        kind,
        default,
        scopes,
        restart: false,
    };
    vec![
        item(
            "window.theme",
            "外观 · 颜色主题",
            "明暗 深色 浅色 自动 dark light",
            Choice {
                choices: &["system", "dark", "light"],
            },
            json!("system"),
            USER,
        ),
        item(
            "editor.fontSize",
            "编辑器 · 字号",
            "字体 大小 font size",
            Number { min: 9, max: 36 },
            json!(14),
            ALL,
        ),
        item(
            "editor.fontFamily",
            "编辑器 · 字体",
            "代码 字形 font family",
            Choice {
                choices: &["SF Mono", "Menlo", "Monaco", "Courier New"],
            },
            json!("SF Mono"),
            ALL,
        ),
        item(
            "editor.lineHeight",
            "编辑器 · 行高 (%)",
            "行距 line height",
            Number { min: 110, max: 220 },
            json!(160),
            ALL,
        ),
        item(
            "editor.tabSize",
            "编辑器 · 缩进宽度",
            "空格 制表符 tab indent",
            Number { min: 1, max: 12 },
            json!(2),
            ALL,
        ),
        item(
            "editor.wrap",
            "编辑器 · 自动换行",
            "折行 soft wrap",
            Toggle,
            json!(false),
            ALL,
        ),
        item(
            "editor.formatOnSave",
            "编辑器 · 保存时格式化",
            "保存自动格式化 format on save",
            Toggle,
            json!(false),
            ALL,
        ),
        item(
            "explorer.hidden",
            "目录 · 显示隐藏文件",
            "隐藏项 点文件 dotfiles",
            Toggle,
            json!(false),
            ALL,
        ),
        item(
            "explorer.ignored",
            "目录 · 显示忽略文件",
            "gitignore ignored",
            Toggle,
            json!(false),
            ALL,
        ),
        item(
            "explorer.compact",
            "目录 · 紧凑文件夹",
            "单子目录 compact",
            Toggle,
            json!(true),
            ALL,
        ),
        item(
            "terminal.fontSize",
            "终端 · 字号",
            "字体 命令行 Claude Codex font",
            Number { min: 9, max: 36 },
            json!(13),
            USER,
        ),
        item(
            "terminal.position",
            "终端 · 面板位置",
            "放到右边 底部 terminal",
            Choice {
                choices: &["bottom", "right"],
            },
            json!("bottom"),
            USER,
        ),
    ]
}
impl Definition {
    pub fn get(key: &str) -> Result<Self> {
        catalog()
            .into_iter()
            .find(|d| d.key == key)
            .ok_or(Fault::Unknown)
    }
    pub fn check(&self, scope: Scope, value: Option<&Value>) -> Result<()> {
        if !self.scopes.contains(&scope) && !matches!(scope, Scope::Environment | Scope::Argument) {
            return Err(Fault::Forbidden);
        }
        let Some(v) = value else { return Ok(()) };
        let valid = match self.kind {
            Kind::Toggle => v.is_boolean(),
            Kind::Choice { choices } => v.as_str().is_some_and(|s| choices.contains(&s)),
            Kind::Number { min, max } => v.as_i64().is_some_and(|x| (min..=max).contains(&x)),
        };
        if valid {
            Ok(())
        } else {
            Err(Fault::Invalid)
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub scope: Scope,
    pub value: Value,
}
#[derive(Serialize)]
pub struct Effective {
    #[serde(flatten)]
    pub definition: Definition,
    pub layers: Vec<Source>,
    pub effective: Source,
}
pub type Layers = Vec<(Scope, Settings)>;
pub fn resolve(definition: Definition, layers: &Layers) -> Result<Effective> {
    let mut sources = vec![Source {
        scope: Scope::Default,
        value: definition.default.clone(),
    }];
    for (scope, settings) in layers {
        if let Some(value) = settings.get(definition.key) {
            definition.check(*scope, Some(value))?;
            sources.push(Source {
                scope: *scope,
                value: value.clone(),
            });
        }
    }
    let effective = sources.last().ok_or(Fault::Invalid)?.clone();
    Ok(Effective {
        definition,
        layers: sources,
        effective,
    })
}
pub fn change(values: &mut Settings, key: &str, desired: &Option<Value>) {
    if let Some(value) = desired {
        values.insert(key.to_owned(), value.clone());
    } else {
        values.remove(key);
    }
}

#[derive(Serialize)]
pub struct Command {
    pub id: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub key: &'static str,
    pub keywords: &'static str,
}
pub fn commands() -> Vec<Command> {
    [
        (
            "workspace.open",
            "打开文件或文件夹",
            "文件",
            "⌘O",
            "open 打开项目",
        ),
        ("workspace.add", "添加根目录", "文件", "⇧⌘O", "add root"),
        (
            "workspace.recent",
            "打开最近项目",
            "文件",
            "",
            "recent 重开",
        ),
        (
            "workspace.trust",
            "管理项目信任",
            "文件",
            "",
            "trust 只读 执行",
        ),
        ("workspace.close", "关闭工作区", "文件", "⇧⌘W", "close"),
        (
            "commands.open",
            "查找命令和设置",
            "视图",
            "⇧⌘P",
            "palette 命令面板",
        ),
        (
            "settings.open",
            "设置",
            "视图",
            "⌘,",
            "preferences 配置 偏好",
        ),
    ]
    .into_iter()
    .map(|(id, title, group, key, keywords)| Command {
        id,
        title,
        group,
        key,
        keywords,
    })
    .collect()
}

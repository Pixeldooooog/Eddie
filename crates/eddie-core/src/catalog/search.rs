use super::catalog;
use crate::otto::Focus;

pub fn search(query: &str, focus: Focus) -> Vec<&'static str> {
    let text = query.trim().to_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|s| text.contains(s));
    let catalog = catalog();
    if let Some(item) = catalog
        .iter()
        .find(|d| text.contains(&d.key.to_lowercase()))
    {
        return vec![item.key];
    }
    if has(&[
        "字号",
        "字体",
        "字大",
        "字小",
        "字太",
        "font",
        "文字大小",
        "字形",
        "大一点字",
        "字调",
    ]) {
        if has(&[
            "终端",
            "命令行",
            "助手",
            "terminal",
            "shell",
            "claude",
            "codex",
        ]) {
            return vec!["terminal.fontSize"];
        }
        if has(&["舒服", "好看", "清晰", "看不清", "舒适"]) {
            return vec!["editor.fontSize", "editor.lineHeight", "editor.fontFamily"];
        }
        if has(&[
            "字体名称",
            "字体类型",
            "字形",
            "font family",
            "menlo",
            "monaco",
            "sf mono",
            "courier new",
        ]) {
            return vec!["editor.fontFamily"];
        }
        return match focus {
            _ if has(&["代码", "编辑", "editor"]) || focus == Focus::Editor => {
                vec!["editor.fontSize"]
            }
            Focus::Terminal => vec!["terminal.fontSize"],
            _ => vec!["editor.fontSize", "terminal.fontSize"],
        };
    }
    let names: &[(&str, &[&str])] = &[
        (
            "editor.formatOnSave",
            &["格式化", "format on save", "auto format"],
        ),
        ("editor.lineHeight", &["行高", "行距", "line height"]),
        (
            "editor.tabSize",
            &["缩进", "制表", "几格", "四格", "两格", "tab size", "indent"],
        ),
        ("editor.wrap", &["折行", "换行", "wrap"]),
        (
            "window.theme",
            &[
                "颜色主题",
                "暗色",
                "深色",
                "浅色",
                "主题",
                "夜间",
                "外观",
                "亮色",
                "theme",
                "dark mode",
                "light mode",
            ],
        ),
        (
            "explorer.hidden",
            &[
                "隐藏文件",
                "隐藏项",
                "点文件",
                "隐藏目录",
                "dotfiles",
                "hidden files",
            ],
        ),
        ("explorer.ignored", &["忽略", "gitignore", "ignored files"]),
        (
            "explorer.compact",
            &["紧凑", "合并目录", "单子目录", "compact folder"],
        ),
        (
            "terminal.position",
            &[
                "终端位置",
                "右边",
                "右侧",
                "底部",
                "下边",
                "terminal position",
            ],
        ),
    ];
    let hits = names
        .iter()
        .filter(|(_, terms)| has(terms))
        .map(|(key, _)| *key)
        .collect::<Vec<_>>();
    if !hits.is_empty() {
        return hits;
    }
    if text.is_empty() || text.chars().count() < 2 || text.len() > 180 {
        return vec![];
    }
    let terms = text.split_whitespace().collect::<Vec<_>>();
    catalog
        .into_iter()
        .filter(|d| {
            let all = format!("{} {} {}", d.title, d.key, d.aliases).to_lowercase();
            terms.iter().all(|s| all.contains(*s))
        })
        .map(|d| d.key)
        .collect()
}

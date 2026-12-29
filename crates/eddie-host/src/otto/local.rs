use eddie_core::{
    catalog::{search, Scope},
    otto::{Focus, Suggestion as S},
};
pub fn suggestions(question: &str, focus: Focus, preview: bool) -> Vec<S> {
    let text = question.trim().to_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|term| text.contains(term));
    let inspect = has(&["为什么", "为何", "来源", "生效", "覆盖", "怎么会", "why"]);
    if has(&["内存", "占用", "资源", "memory", "进程"]) {
        return vec![S::Services {}];
    }
    if has(&["最近", "上次", "之前", "recent"]) {
        let query = ["go", "java", "rust", "python", "swift"]
            .into_iter()
            .find(|q| {
                text.split(|c: char| !c.is_ascii_alphabetic())
                    .any(|t| t == *q)
            })
            .unwrap_or("");
        return vec![S::Recent {
            query: query.into(),
        }];
    }
    if has(&["跳转", "语言服务", "补全", "lsp", "诊断"]) {
        let language = text
            .split(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '+' | '#'))
            .find(|s| !s.is_empty() && *s != "lsp")
            .unwrap_or("");
        return vec![S::Language {
            language: language.into(),
        }];
    }
    if has(&["当前文件", "目录树", "文件树"]) && has(&["定位", "在哪", "显示", "找到"])
    {
        return vec![S::Reveal {}];
    }
    let keys = search(&text, focus);
    if preview
        && !inspect
        && !has(&[
            "不要", "别", "如何", "怎么", "哪里", "在哪", "是否", "吗", "?", "？",
        ])
        && keys.len() == 1
    {
        if keys[0] == "editor.formatOnSave"
            && has(&["项目", "工程"])
            && has(&["关闭", "禁用", "关掉"])
        {
            return vec![S::Preview {
                key: keys[0].into(),
                scope: Scope::Project,
                value: false.into(),
            }];
        }
        if keys[0] == "terminal.position" && has(&["终端"]) && has(&["放", "移", "改到"]) {
            let right = has(&["右边", "右侧"]);
            if right != has(&["下边", "底部"]) {
                return vec![S::Layout {
                    position: if right { "right" } else { "bottom" }.into(),
                }];
            }
        }
    }
    if keys.is_empty() {
        return vec![S::Commands {
            query: question.chars().take(45).collect(),
        }];
    }
    keys.into_iter()
        .take(16)
        .map(|k| {
            if inspect {
                S::Inspect { key: k.into() }
            } else {
                S::Open { key: k.into() }
            }
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spoken_requests_keep_navigation_separate_from_writes() {
        for (q, expected) in [
            ("为什么只有这个文件缩进是四格", "settings.inspect"),
            ("只关闭当前项目保存时格式化", "settings.preview"),
            ("如何关闭项目保存时格式化", "settings.open"),
            ("把终端放到右边", "layout.preview"),
            ("上次那个 Go 项目在哪", "workspace.recent"),
            ("Java 为什么不能跳转", "language.inspect"),
            ("谁占内存最多", "services.inspect"),
        ] {
            let v = suggestions(q, Focus::Other, true);
            assert_eq!(v[0].id(), expected);
            v[0].validate(true, true).unwrap();
        }
        assert_eq!(suggestions("字体在哪调", Focus::Other, false).len(), 2);
        assert_eq!(suggestions("把字体弄舒服点", Focus::Editor, true).len(), 3);
    }
}

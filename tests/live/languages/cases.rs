use serde_json::{json, Value};
use std::{fs, path::Path};

pub struct Case {
    pub language: &'static str,
    pub path: &'static str,
    pub source: &'static str,
    pub definition: &'static str,
    pub expected_line: u32,
    pub expected_column: u32,
    pub extra: Option<(&'static str, &'static str)>,
}
impl Case {
    pub fn write(&self, dir: &Path) {
        fs::write(dir.join(self.path), self.source).unwrap();
        if let Some((path, text)) = self.extra {
            fs::write(dir.join(path), text).unwrap()
        }
        if self.language == "go" {
            fs::write(dir.join("go.mod"), "module local.invalid/shop\n\ngo 1.22\n").unwrap()
        }
    }
    pub fn position(&self) -> Value {
        let offset = self.source.rfind("price(").unwrap();
        let before = &self.source[..offset];
        let line = before.bytes().filter(|x| *x == b'\n').count();
        let utf16 = before.rsplit('\n').next().unwrap().encode_utf16().count();
        json!({"line":line,"utf16":utf16})
    }
    pub fn invalid(&self) -> String {
        let offset = self.source.rfind("price(").unwrap();
        format!(
            "{}unknownSymbol{}",
            &self.source[..offset],
            &self.source[offset + 5..]
        )
    }
}
pub fn cases() -> Vec<Case> {
    let mut cases=vec![
        Case{
            language:"go",path:"订单.go",definition:"api.go",expected_line:1,expected_column:5,
            source:"package shop\nfunc total()int{ /* 中文🍎 */return price(3) }\n",
            extra:Some(("api.go","package shop\nfunc price(n int) int { return n * 2 }\n")),
        },
        Case{language:"swift",path:"main.swift",definition:"main.swift",expected_line:0,expected_column:5,
            source:"func price(_ n: Int) -> Int { return n * 2 }\nfunc total() -> Int { /* 中文🍎 */return price(3) }\n",extra:None}
    ];
    for (language, path) in [
        ("c", "订单.c"),
        ("cpp", "订单.cpp"),
        ("objectivec", "订单.m"),
    ] {
        cases.push(Case {
            language,
            path,
            definition: "api.h",
            expected_line: 0,
            expected_column: 18,
            source: "#include \"api.h\"\nint total(void){ /* 中文🍎 */return price(3); }\n",
            extra: Some((
                "api.h",
                "static inline int price(int n) { return n * 2; }\n",
            )),
        });
    }
    cases
}

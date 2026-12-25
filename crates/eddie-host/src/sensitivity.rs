use regex::Regex;
use std::sync::LazyLock;

pub static SENSITIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
 r"(?i)(?:^|[/\s])(?:\.env(?:$|[\s.])|id_(?:rsa|ed25519)|credentials(?:$|[./])|\.npmrc|\.netrc)|\.(?:pem|key|p12|pfx)(?:$|\s)|(?:api[_-]?key|password|secret|access[_-]?token|authorization)\s*[:=]|-----BEGIN .{0,24}PRIVATE KEY|(?:sk-|ghp_|github_pat_|AKIA)[\w-]{8,}").unwrap()
});

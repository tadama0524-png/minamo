// ホスト名による簡易広告ブロック
use std::collections::HashSet;
use url::Url;

pub struct AdBlock(HashSet<String>);

impl AdBlock {
    pub fn load() -> Self {
        // ファイルが無ければ空（何もブロックしない）
        let text = std::fs::read_to_string("adblock.txt").unwrap_or_default();
        let list = text.lines().map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_lowercase);
        AdBlock(list.collect())
    }

    // a.b.example.com なら、左から1区切りずつ削って調べる
    pub fn is_blocked(&self, url: &Url) -> bool {
        let mut host = url.host_str().unwrap_or("");
        loop {
            if self.0.contains(host) {
                return true;
            }
            match host.split_once('.') {
                Some((_, rest)) => host = rest,
                None => return false,
            }
        }
    }
}

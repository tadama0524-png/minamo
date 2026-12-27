// ツールバーとタブバーはHTMLで描く（見た目を直しやすい）。
// ボタンは minamo://命令 へ移動し、app.rs がそれを受け取る。
use crate::config::Theme;
use url::Url;

pub const HEIGHT: f32 = 80.0;

pub fn page(t: &Theme) -> anyhow::Result<Url> {
    let html = include_str!("toolbar.html")
        .replace("$bg", &t.background).replace("$primary", &t.primary)
        .replace("$accent", &t.accent).replace("$text", &t.text)
        .replace("$border", &t.border).replace("$off", &t.tab_inactive)
        .replace("$on", &t.tab_active);
    let path = std::env::temp_dir().join(format!("minamo-{}.html", std::process::id()));
    std::fs::write(&path, html)?;
    Url::from_file_path(&path).map_err(|_| anyhow::anyhow!("パス変換に失敗"))
}

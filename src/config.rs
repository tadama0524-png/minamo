// config.toml を構造体に読み込む
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Config {
    pub home: String,
    pub search: String,
    pub theme: Theme,
}

#[derive(Deserialize)]
pub struct Theme {
    pub background: String,
    pub primary: String,
    pub accent: String,
    pub text: String,
    pub border: String,
    pub tab_inactive: String,
    pub tab_active: String,
}

pub fn load() -> anyhow::Result<Config> {
    let text = std::fs::read_to_string("config.toml")?;
    Ok(toml::from_str(&text)?)
}

// 入り口。設定を読み、イベントループを回すだけ。
mod adblock;
mod app;
mod config;
mod input;
mod ui;

fn main() -> anyhow::Result<()> {
    // HTTPSに使う暗号ライブラリを最初に登録する
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| anyhow::anyhow!("暗号ライブラリの初期化に失敗"))?;
    app::run(config::load()?)
}

# Minamo（水面）MVP

**未コンパイルです。** Servo 0.9.0 のソースと照合して書いていますが、一部の型名・引数はエラーが出る可能性があります。

## macOSでのビルド
1. `xcode-select --install`
2. rustup を入れる（Rust 1.88以上）
3. `brew install cmake pkg-config uv`（不足があれば Servo Book の macOS 手順を参照）
4. このフォルダで `cargo run --release`（初回は長時間・大容量）

Apple Silicon / Intel はそれぞれの Mac でビルドします。配布には署名と公証が必要です。
config.toml と adblock.txt は実行フォルダから読みます。

## Linux対応の注意
- OpenGL、fontconfig、freetype、X11/Wayland などの開発パッケージが必要
- Wayland と X11 の両方で、描画・拡大率・入力を確認する

## 依頼内容との違い
- 描画は wgpu ではなく Servo の OpenGL コンテキスト（WebView の描画方式に合わせた）
- 通信は Servo が行うため、reqwest / tokio / fetch.rs は不要
- モジュールは少なく統合（engine は app.rs、tabbar は toolbar.html）
- テーマは config.toml で変更

## 未対応（TODO）
日本語IME、ショートカット、コピー＆ペースト、右クリック、ダイアログ、新規ウィンドウ、ダウンロード、履歴保存

## 次の機能候補
日本語入力 / ショートカット / ブックマーク / 自動更新 / 縦タブと和色テーマ

## 学習リソース
- The Rust Programming Language（日本語版あり）
- Rust by Example
- Servo Book と servo クレートの examples/winit_minimal.rs

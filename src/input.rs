// winit のキーを Servo のキーに変換する
use servo::{Key, NamedKey};
use winit::keyboard::{Key as W, NamedKey as N};

pub fn key(k: &W) -> Option<Key> {
    Some(match k {
        W::Character(s) => Key::Character(s.to_string()),
        W::Named(N::Space) => Key::Character(" ".into()),
        W::Named(N::Enter) => Key::Named(NamedKey::Enter),
        W::Named(N::Backspace) => Key::Named(NamedKey::Backspace),
        W::Named(N::Delete) => Key::Named(NamedKey::Delete),
        W::Named(N::Tab) => Key::Named(NamedKey::Tab),
        W::Named(N::ArrowLeft) => Key::Named(NamedKey::ArrowLeft),
        W::Named(N::ArrowRight) => Key::Named(NamedKey::ArrowRight),
        W::Named(N::ArrowUp) => Key::Named(NamedKey::ArrowUp),
        W::Named(N::ArrowDown) => Key::Named(NamedKey::ArrowDown),
        _ => return None, // TODO: 他のキー、修飾キー、日本語入力(IME)
    })
}

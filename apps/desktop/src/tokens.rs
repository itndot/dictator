//! Design tokens shared with every shell: `design/tokens.json`.
use serde_json::Value;
use std::sync::OnceLock;

static RAW: &str = include_str!("../../../design/tokens.json");

fn root() -> &'static Value {
    static V: OnceLock<Value> = OnceLock::new();
    V.get_or_init(|| serde_json::from_str(RAW).expect("design/tokens.json"))
}

fn at(path: &str) -> &'static Value {
    let mut v = root();
    for p in path.split('.') {
        v = &v[p];
    }
    v
}

pub fn f(path: &str) -> f32 {
    at(path).as_f64().unwrap_or_else(|| panic!("token {path}")) as f32
}

pub fn ms(path: &str) -> std::time::Duration {
    std::time::Duration::from_millis(f(path) as u64)
}

pub fn curve(path: &str) -> [f32; 4] {
    let a = at(path).as_array().unwrap_or_else(|| panic!("token {path}"));
    let g = |i: usize| a[i].as_f64().unwrap_or(0.0) as f32;
    [g(0), g(1), g(2), g(3)]
}

/// `#RRGGBB` or `#RRGGBBAA` → (r, g, b, a).
pub fn color(path: &str) -> [u8; 4] {
    let s = at(path).as_str().unwrap_or_else(|| panic!("token {path}")).trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0);
    [p(0), p(2), p(4), if s.len() >= 8 { p(6) } else { 255 }]
}

/// Shared UI string from `design/tokens.json` (`strings.<lang>.<key>`), `lang` is "ru" or "en".
pub fn string(lang: &str, key: &str) -> Option<&'static str> {
    root()["strings"][lang][key].as_str()
}

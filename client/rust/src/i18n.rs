//! Interface translation from content/locale/<lang>.json (the same file the
//! server uses). Exact phrases first, then known names inside longer texts.

use std::cell::RefCell;
use std::collections::HashMap;

use serde::Deserialize;

#[derive(Deserialize, Default)]
struct File {
    #[serde(default)]
    phrases: HashMap<String, String>,
}

#[derive(Default)]
struct Table {
    phrases: HashMap<String, String>,
    names: Vec<String>,
    cache: HashMap<String, String>,
}

thread_local! {
    static TABLE: RefCell<Table> = RefCell::new(Table::default());
}

pub const LANGUAGES: [(&str, &str); 2] = [("en", "English"), ("ru", "Русский")];

/// Switches the interface language ("en" needs no dictionary).
pub fn set_language(lang: &str) {
    let mut t = Table::default();
    if lang != "en" {
        if let Some(dir) = crate::content::find_content_dir() {
            let path = dir.join("locale").join(format!("{lang}.json"));
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Ok(f) = serde_json::from_str::<File>(&text) {
                    t.names = f
                        .phrases
                        .keys()
                        .filter(|k| k.chars().count() >= 3)
                        .cloned()
                        .collect();
                    t.names.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
                    t.phrases = f.phrases;
                }
            }
        }
    }
    TABLE.with(|c| *c.borrow_mut() = t);
}

fn is_word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// Translates a piece of interface text.
pub fn tr(s: &str) -> String {
    TABLE.with(|c| {
        let mut t = c.borrow_mut();
        if t.phrases.is_empty() || s.is_empty() {
            return s.to_string();
        }
        if let Some(v) = t.cache.get(s) {
            return v.clone();
        }
        let out = if let Some(v) = t.phrases.get(s) {
            v.clone()
        } else if let Some(v) = t.phrases.get(s.trim()) {
            s.replace(s.trim(), v)
        } else {
            let mut out = s.to_string();
            for k in &t.names {
                if !out.contains(k.as_str()) {
                    continue;
                }
                let mut res = String::new();
                let mut rest = out.as_str();
                while let Some(i) = rest.find(k.as_str()) {
                    let before = rest[..i].chars().last();
                    let after = rest[i + k.len()..].chars().next();
                    res.push_str(&rest[..i]);
                    if !is_word(before) && !is_word(after) {
                        res.push_str(&t.phrases[k]);
                    } else {
                        res.push_str(k);
                    }
                    rest = &rest[i + k.len()..];
                }
                res.push_str(rest);
                out = res;
            }
            out
        };
        t.cache.insert(s.to_string(), out.clone());
        out
    })
}

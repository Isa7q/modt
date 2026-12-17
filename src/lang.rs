//! English (default) and Brazilian Portuguese.

use serde::Deserialize;
use std::sync::OnceLock;

/// The text in the selected language.
pub fn tr(en: &'static str, pt_br: &'static str) -> &'static str {
    if is_pt_br() { pt_br } else { en }
}

fn is_pt_br() -> bool {
    static PT_BR: OnceLock<bool> = OnceLock::new();
    *PT_BR.get_or_init(|| parse(&selected()))
}

/// `MOTD_LANG`, else `language:` in `language.yml`.
fn selected() -> String {
    #[derive(Deserialize)]
    struct Choice {
        language: String,
    }
    std::env::var("MOTD_LANG").unwrap_or_else(|_| {
        serde_yaml_ng::from_str::<Choice>(&crate::config::read("language.yml"))
            .map_or_else(|_| "en".to_string(), |c| c.language)
    })
}

/// Anything that is not Brazilian Portuguese means English.
fn parse(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().replace(['-', '_'], "").as_str(),
        "ptbr" | "pt"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepted_spellings() {
        for value in ["pt-br", "pt_BR", "ptbr", "PT"] {
            assert!(parse(value), "{value}");
        }
        for value in ["en", "", "fr"] {
            assert!(!parse(value), "{value}");
        }
    }
}

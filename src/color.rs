//! Color themes: nine semantic colors per theme, built in or from `~/.config/modt/themes`.

use crate::lang::tr;
use serde::Deserialize;

macro_rules! built_in {
    ($($name:literal),+) => {
        &[$(($name, include_str!(concat!("../themes/", $name, ".yml")))),+]
    };
}

pub const DEFAULT_THEME: &str = "catppuccin-mocha";

pub const BUILT_IN: &[(&str, &str)] = built_in!(
    "catppuccin-mocha",
    "catppuccin-macchiato",
    "catppuccin-frappe",
    "catppuccin-latte",
    "dracula",
    "gruvbox-dark",
    "nord",
    "tokyo-night"
);

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    text: String,
    accent: String,
    ok: String,
    warn: String,
    critical: String,
    blue: String,
    teal: String,
    peach: String,
    lavender: String,
}

impl Theme {
    fn hex(&self, role: &str) -> &str {
        match role {
            "accent" | "primaria" | "label" | "numeros" | "barra_preenchida" => &self.accent,
            "ok" => &self.ok,
            "warn" | "barra_alerta" => &self.warn,
            "critical" | "barra_critica" => &self.critical,
            "blue" => &self.blue,
            "teal" => &self.teal,
            "peach" => &self.peach,
            "lavender" => &self.lavender,
            _ => &self.text,
        }
    }

    fn all(&self) -> [&str; 9] {
        [
            &self.text,
            &self.accent,
            &self.ok,
            &self.warn,
            &self.critical,
            &self.blue,
            &self.teal,
            &self.peach,
            &self.lavender,
        ]
    }

    fn parse(yml: &str) -> Result<Theme, String> {
        let theme: Theme = serde_yaml_ng::from_str(yml).map_err(|e| e.to_string())?;
        let bad = theme.all().into_iter().find(|c| ansi(c).is_none());
        if let Some(bad) = bad.map(str::to_string) {
            return Err(format!(
                "{} '{bad}', #rrggbb",
                tr("invalid color", "cor inválida")
            ));
        }
        Ok(theme)
    }
}

/// `#rrggbb` to a 24-bit foreground escape.
fn ansi(hex: &str) -> Option<String> {
    let digits = hex.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(digits, 16).ok()?;
    Some(format!(
        "\x1b[38;2;{};{};{}m",
        n >> 16,
        (n >> 8) & 255,
        n & 255
    ))
}

/// The user's theme file wins over a built-in one with the same name.
fn load(name: &str) -> Result<Theme, String> {
    // The name becomes part of a path.
    let safe = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !safe {
        return Err(tr("invalid theme name", "nome de tema inválido").to_string());
    }
    let user = crate::config::config_dir()
        .and_then(|d| std::fs::read_to_string(d.join(format!("themes/{name}.yml"))).ok());
    match user {
        Some(yml) => Theme::parse(&yml),
        None => BUILT_IN
            .iter()
            .find(|(n, _)| *n == name)
            .ok_or_else(|| tr("theme not found", "tema não encontrado").to_string())
            .and_then(|(_, yml)| Theme::parse(yml)),
    }
}

/// `MOTD_THEME`, else `theme:` in `theme.yml`.
pub fn selected() -> String {
    #[derive(Deserialize)]
    struct Choice {
        theme: String,
    }
    std::env::var("MOTD_THEME").ok().unwrap_or_else(|| {
        serde_yaml_ng::from_str::<Choice>(&crate::config::read("theme.yml"))
            .map_or_else(|_| DEFAULT_THEME.to_string(), |c| c.theme)
    })
}

/// A colored panel label. Only the text is padded: escape codes take no columns.
pub fn field(color: &str, label: &str, reset: &str) -> String {
    format!("{color}{label:<10}{reset}")
}

pub struct ColorResolver {
    theme: Theme,
}

impl ColorResolver {
    pub fn new(name: &str) -> Self {
        let theme = load(name).unwrap_or_else(|e| {
            eprintln!(
                "{} '{name}': {e}. {} {DEFAULT_THEME}.",
                tr("Warning: theme", "Aviso: tema"),
                tr("Using", "Usando")
            );
            Theme::parse(BUILT_IN[0].1).expect("built-in theme")
        });
        ColorResolver { theme }
    }

    /// Escape sequence for a role; unknown roles get the text color.
    pub fn get_color(&self, role: &str) -> String {
        ansi(self.theme.hex(role)).unwrap_or_default()
    }
}

/// One line per built-in theme, with a swatch of its colors.
pub fn list() -> String {
    let current = selected();
    BUILT_IN
        .iter()
        .filter_map(|(name, yml)| {
            let theme = Theme::parse(yml).ok()?;
            let swatch: String = theme
                .all()
                .iter()
                .filter_map(|c| ansi(c))
                .map(|c| format!("{c}██"))
                .collect();
            let mark = if *name == current { "*" } else { " " };
            Some(format!("{mark} {name:<22}{swatch}\x1b[0m\n"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_theme_is_valid() {
        for (name, yml) in BUILT_IN {
            assert!(Theme::parse(yml).is_ok(), "{name}");
        }
        assert_eq!(BUILT_IN[0].0, DEFAULT_THEME);
    }

    #[test]
    fn hex_colors() {
        assert_eq!(ansi("#cba6f7").unwrap(), "\x1b[38;2;203;166;247m");
        for bad in ["cba6f7", "#fff", "#gggggg", "#+12345"] {
            assert!(ansi(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn theme_names_cannot_leave_the_themes_directory() {
        assert!(load("../../etc/passwd").is_err());
        assert!(load("no-such-theme").is_err());
    }
}

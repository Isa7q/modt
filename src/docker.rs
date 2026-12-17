//! Docker panel: running/total bar, chart by category and an icon grid.

use crate::ModuleConfig;
use crate::color::ColorResolver;
use crate::lang::tr;
use std::collections::BTreeMap;

const WIDTH: usize = 56;
const COLUMNS: usize = 3;
const NAME_WIDTH: usize = 16;
const SHOWN: usize = 15;
const OTHER: usize = 6;

/// Category key (used in `apps`), icon (Nerd Font) and theme color.
const CATEGORIES: [(&str, &str, &str); 7] = [
    ("media", "\u{f008}", "accent"),
    ("arr", "\u{f002}", "blue"),
    ("downloads", "\u{f019}", "teal"),
    ("network", "\u{f0ac}", "peach"),
    ("database", "\u{f1c0}", "warn"),
    ("dev", "\u{f121}", "ok"),
    ("other", "\u{f308}", "lavender"),
];

/// (name fragment, category index, icon). The first match wins.
const APPS: &[(&str, usize, &str)] = &[
    ("jellyfin", 0, "\u{f26c}"),
    ("navidrome", 0, "\u{f001}"),
    ("komga", 0, "\u{f02d}"),
    ("kavita", 0, "\u{f02d}"),
    ("seerr", 0, "\u{f008}"),
    ("lastfm", 0, "\u{f202}"),
    ("dispatcharr", 0, "\u{f26c}"),
    ("radarr", 1, "\u{f008}"),
    ("sonarr", 1, "\u{f26c}"),
    ("lidarr", 1, "\u{f025}"),
    ("bazarr", 1, "\u{f20a}"),
    ("prowlarr", 1, "\u{f002}"),
    ("jackett", 1, "\u{f002}"),
    ("autobrr", 1, "\u{f0e7}"),
    ("soularr", 1, "\u{f025}"),
    ("cross-seed", 1, "\u{f074}"),
    ("speedtest", 3, "\u{f0e4}"),
    ("qbit", 2, "\u{f019}"),
    ("qui", 2, "\u{f0e4}"),
    ("slskd", 2, "\u{f001}"),
    ("aria", 2, "\u{f019}"),
    ("jdownloader", 2, "\u{f019}"),
    ("pyload", 2, "\u{f019}"),
    ("airdcpp", 2, "\u{f0c0}"),
    ("nginx", 3, "\u{e776}"),
    ("pihole", 3, "\u{f132}"),
    ("unifi-db", 4, "\u{e7a4}"),
    ("unifi", 3, "\u{f1eb}"),
    ("flaresolverr", 3, "\u{f06d}"),
    ("mariadb", 4, "\u{e704}"),
    ("couchdb", 4, "\u{f1c0}"),
    ("adminer", 4, "\u{f1c0}"),
    ("mongo", 4, "\u{e7a4}"),
    ("gitea", 5, "\u{f1d3}"),
    ("syncthing", 6, "\u{f021}"),
    ("apprise", 6, "\u{f0f3}"),
    ("thelounge", 6, "\u{f086}"),
    ("translate", 6, "\u{f1ab}"),
];

struct Container {
    name: String,
    category: usize,
    icon: &'static str,
    running: bool,
    unhealthy: bool,
}

/// Name shown in the chart.
fn label(key: &str) -> &'static str {
    match key {
        "media" => tr("Media", "Mídia"),
        "arr" => tr("Arr/search", "Arr/busca"),
        "downloads" => "Downloads",
        "network" => tr("Network", "Rede"),
        "database" => tr("Database", "Banco"),
        "dev" => "Dev",
        _ => tr("Other", "Outros"),
    }
}

/// A category from `apps`: its key, or its name in either language.
fn category_of(value: &str) -> Option<usize> {
    let value = value.to_lowercase();
    let key = match value.as_str() {
        "mídia" => "media",
        "arr/busca" | "arr/search" => "arr",
        "rede" => "network",
        "banco" => "database",
        "outros" => "other",
        other => other,
    };
    CATEGORIES.iter().position(|c| c.0 == key)
}

/// The user's `apps` entries come first, then the built-in list.
fn classify(name: &str, apps: &BTreeMap<String, String>) -> (usize, &'static str) {
    let custom = apps
        .iter()
        .find(|(fragment, _)| name.contains(fragment.as_str()));
    if let Some((_, value)) = custom
        && let Some(category) = category_of(value)
    {
        return (category, CATEGORIES[category].1);
    }
    APPS.iter()
        .find(|(fragment, _, _)| name.contains(fragment))
        .map(|&(_, category, icon)| (category, icon))
        .unwrap_or((OTHER, CATEGORIES[OTHER].1))
}

/// Position in the user's `main` list; containers outside it come after, keeping their order.
fn rank(name: &str, main: &[String]) -> usize {
    main.iter().position(|m| m == name).unwrap_or(main.len())
}

fn parse(stdout: &str, apps: &BTreeMap<String, String>) -> Vec<Container> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let (name, status, state) = (parts.next()?, parts.next()?, parts.next()?);
            let (category, icon) = classify(name, apps);
            Some(Container {
                name: name.to_string(),
                category,
                icon,
                running: state == "running",
                unhealthy: status.contains("unhealthy"),
            })
        })
        .collect()
}

pub fn print_docker(config: &ModuleConfig, resolver: &ColorResolver) {
    let title = resolver.get_color("primaria");
    let text = resolver.get_color("texto");
    let reset = "\x1b[0m";
    println!(
        "\n{title}\u{f308}  {}{reset}",
        tr("Docker Status", "Status do Docker")
    );

    let output = std::process::Command::new("docker")
        .args([
            "ps",
            "-a",
            "--format",
            "{{.Names}}\t{{.Status}}\t{{.State}}",
        ])
        .output();
    let stdout = match output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).into_owned(),
        _ => {
            println!(
                "  {}",
                tr(
                    "Could not get the Docker status",
                    "Erro ao obter status do Docker"
                )
            );
            return;
        }
    };

    let apps = config.apps.clone().unwrap_or_default();
    let main = config.main.clone().unwrap_or_default();
    let mut all = parse(&stdout, &apps);
    all.sort_by(|a, b| (a.category, &a.name).cmp(&(b.category, &b.name)));
    let total = all.len();
    if total == 0 {
        println!("  {}", tr("No containers", "Nenhum container"));
        return;
    }

    let running = all.iter().filter(|c| c.running).count();
    let unhealthy = all.iter().filter(|c| c.running && c.unhealthy).count();
    let stopped = total - running;
    let (green, yellow, red) = (
        resolver.get_color("ok"),
        resolver.get_color("warn"),
        resolver.get_color("critical"),
    );

    let healthy_cells = (running - unhealthy) * WIDTH / total;
    let unhealthy_cells = (unhealthy * WIDTH).div_ceil(total);
    let stopped_cells = WIDTH.saturating_sub(healthy_cells + unhealthy_cells);
    println!(
        "  {green}{}{yellow}{}{red}{}{reset}",
        "█".repeat(healthy_cells),
        "█".repeat(unhealthy_cells),
        "█".repeat(stopped_cells),
    );
    println!(
        "  {green}●{text} {running} {}   {yellow}●{text} {unhealthy} {}   {red}●{text} {stopped} {}{reset}\n",
        tr("running", "ativos"),
        tr("unhealthy", "com problema"),
        tr("stopped", "parados")
    );

    let counts: Vec<usize> = (0..CATEGORIES.len())
        .map(|i| all.iter().filter(|c| c.running && c.category == i).count())
        .collect();
    let largest = counts.iter().copied().max().unwrap_or(0).max(1);
    for (&(key, icon, color), &count) in CATEGORIES.iter().zip(&counts) {
        if count == 0 {
            continue;
        }
        let cells = (count * 36 / largest).max(1);
        let label = label(key);
        println!(
            "  {}{icon}  {text}{label:<11}{}{} {text}{count}{reset}",
            resolver.get_color(color),
            resolver.get_color(color),
            "▇".repeat(cells)
        );
    }
    println!();

    let show_stopped = !config.hide_stopped.unwrap_or(false);
    let mut visible: Vec<&Container> = all.iter().filter(|c| c.running || show_stopped).collect();
    // Without a `main` list the first ones by category are shown.
    visible.sort_by_key(|c| (!c.unhealthy, rank(&c.name, &main)));
    visible.truncate(SHOWN);
    let others = running.saturating_sub(visible.iter().filter(|c| c.running).count());
    for row in visible.chunks(COLUMNS) {
        let mut line = String::from("  ");
        for c in row {
            let color = if !c.running {
                red.clone()
            } else if c.unhealthy {
                yellow.clone()
            } else {
                resolver.get_color(CATEGORIES[c.category].2)
            };
            let name: String = c.name.chars().take(NAME_WIDTH).collect();
            line.push_str(&format!("{color}{} {text}{name:<NAME_WIDTH$} ", c.icon));
        }
        println!("{}{reset}", line.trim_end());
    }
    if others > 0 {
        println!("  {text}+ {others} {}{reset}", tr("others", "outros"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specific_names_win_over_generic_ones() {
        let none = BTreeMap::new();
        assert_eq!(classify("speedtest-tracker", &none).0, 3);
        assert_eq!(classify("unifi-db", &none).0, 4);
        assert_eq!(classify("unifi-network-application", &none).0, 3);
        assert_eq!(classify("something-new", &none).0, OTHER);
    }

    #[test]
    fn user_entries_classify_unknown_containers() {
        let apps = BTreeMap::from([("my-films".to_string(), "Mídia".to_string())]);
        assert_eq!(classify("my-films", &apps).0, 0);
        assert_eq!(rank("b", &["a".to_string(), "b".to_string()]), 1);
        assert_eq!(rank("z", &["a".to_string()]), 1);
    }

    #[test]
    fn parses_state_and_health() {
        let out = "sonarr\tUp 2 days (unhealthy)\trunning\nold\tExited (1)\texited\nbroken line";
        let found = parse(out, &BTreeMap::new());
        assert_eq!(found.len(), 2);
        assert!(found[0].running && found[0].unhealthy);
        assert!(!found[1].running);
    }
}

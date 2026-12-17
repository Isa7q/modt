use crate::color::{ColorResolver, field};
use crate::command::{LIMIT, output_within};
use crate::lang::tr;
use std::fs;
use std::path::Path;
use std::process::Command;

const INTEL: &str = "0x8086";
const AMD: &str = "0x1002";
const NVIDIA: &str = "0x10de";

pub fn print_gpu(resolver: &ColorResolver) {
    let l_color = resolver.get_color("label");
    let n_color = resolver.get_color("numeros");
    let reset = resolver.get_color("reset");

    for mut card in cards(Path::new("/sys/class/drm")) {
        let smi = card
            .nvidia
            .then(|| card.slot.as_deref().and_then(nvidia_smi))
            .flatten();
        if let Some(info) = &smi {
            (card.freq_mhz, card.busy_percent) = (info.freq_mhz, info.busy_percent);
        }
        let model = smi
            .map(|info| info.name)
            .or_else(|| {
                card.slot
                    .as_deref()
                    .and_then(lspci_line)
                    .and_then(|line| model_name(&line))
            })
            .unwrap_or_else(|| tr("Unknown GPU", "GPU desconhecida").to_string());
        let mut details = String::new();
        if let Some(freq) = card.freq_mhz {
            details.push_str(&format!(" @ {n_color}{freq} MHz{reset}"));
        }
        if let Some(busy) = card.busy_percent {
            details.push_str(&format!(
                " ({n_color}{busy}%{reset} {})",
                tr("in use", "em uso")
            ));
        }
        println!(
            "  {:<16} : {n_color}{model}{reset}{details}",
            field(&l_color, "GPU", &reset)
        );
    }
}

struct Card {
    nvidia: bool,
    slot: Option<String>,
    freq_mhz: Option<u32>,
    busy_percent: Option<u32>,
}

fn read_trimmed(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

/// Intel, AMD and NVIDIA cards under `/sys/class/drm` (connectors such as `card0-HDMI-A-1` are skipped).
fn cards(drm: &Path) -> Vec<Card> {
    let mut names: Vec<String> = fs::read_dir(drm)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| {
            n.strip_prefix("card")
                .is_some_and(|i| i.parse::<u32>().is_ok())
        })
        .collect();
    names.sort();

    names
        .iter()
        .filter_map(|name| {
            let card = drm.join(name);
            let device = card.join("device");
            let (freq_mhz, busy_percent) = match read_trimmed(&device.join("vendor"))?.as_str() {
                INTEL => (intel_clock(&card), None),
                // NVIDIA publishes nothing in sysfs; `nvidia-smi` is asked later.
                NVIDIA => (None, None),
                AMD => (
                    read_trimmed(&device.join("pp_dpm_sclk")).and_then(|s| amd_clock(&s)),
                    read_trimmed(&device.join("gpu_busy_percent")).and_then(|s| s.parse().ok()),
                ),
                _ => return None,
            };
            let slot = fs::canonicalize(&device)
                .ok()
                .and_then(|p| p.file_name()?.to_str().map(str::to_string));
            let nvidia = read_trimmed(&device.join("vendor")).as_deref() == Some(NVIDIA);
            Some(Card {
                nvidia,
                slot,
                freq_mhz,
                busy_percent,
            })
        })
        .collect()
}

/// `i915` exposes the clock on the card, `xe` (Arc, such as the B580) per GT.
fn intel_clock(card: &Path) -> Option<u32> {
    [
        "gt_cur_freq_mhz",
        "device/tile0/gt0/freq0/act_freq",
        "device/tile0/gt0/freq0/cur_freq",
    ]
    .iter()
    .find_map(|file| read_trimmed(&card.join(file))?.parse().ok())
}

struct SmiInfo {
    name: String,
    freq_mhz: Option<u32>,
    busy_percent: Option<u32>,
}

/// Needs the proprietary driver; with `nouveau` the name comes from `lspci`.
fn nvidia_smi(slot: &str) -> Option<SmiInfo> {
    let mut command = Command::new("nvidia-smi");
    command.args([
        "--query-gpu=pci.bus_id,name,clocks.sr,utilization.gpu",
        "--format=csv,noheader,nounits",
    ]);
    parse_smi(&output_within(&mut command, LIMIT)?, slot)
}

fn parse_smi(csv: &str, slot: &str) -> Option<SmiInfo> {
    csv.lines().find_map(|line| {
        let mut fields = line.split(',').map(str::trim);
        // The bus id has a longer domain ("00000000:01:00.0") than the sysfs slot.
        if !fields
            .next()?
            .to_lowercase()
            .ends_with(&slot.to_lowercase())
        {
            return None;
        }
        Some(SmiInfo {
            name: fields.next()?.to_string(),
            freq_mhz: fields.next().and_then(|v| v.parse().ok()),
            busy_percent: fields.next().and_then(|v| v.parse().ok()),
        })
    })
}

/// Current clock from `pp_dpm_sclk`, where the active level ends with `*`.
fn amd_clock(levels: &str) -> Option<u32> {
    let active = levels.lines().find(|l| l.trim_end().ends_with('*'))?;
    let value = active.split_whitespace().nth(1)?;
    value.to_lowercase().strip_suffix("mhz")?.parse().ok()
}

fn lspci_line(slot: &str) -> Option<String> {
    let out = Command::new("lspci")
        .args(["-nn", "-s", slot])
        .output()
        .ok()?;
    String::from_utf8(out.stdout)
        .ok()?
        .lines()
        .next()
        .map(str::to_string)
}

/// Commercial name from one `lspci -nn` line.
fn model_name(line: &str) -> Option<String> {
    let rest = &line[line.find("]: ")? + 3..];
    // Drop the trailing "[vendor:device] (rev xx)".
    let name = &rest[..rest.rfind(" [").unwrap_or(rest.len())];
    let name = name.split_once("[AMD/ATI] ").map_or(name, |(_, n)| n);
    // "Navi 23 [Radeon RX 6600]" and "Battlemage G21 [Arc B580]" show the name in the brackets.
    let marketing = name
        .split_once('[')
        .and_then(|(_, n)| n.split_once(']'))
        .map(|(n, _)| n);
    let name = marketing.unwrap_or(name);
    Some(
        name.replace("Intel Corporation ", "")
            .replace("NVIDIA Corporation ", "")
            .trim()
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_lspci() {
        let intel = "00:02.0 VGA compatible controller [0300]: Intel Corporation HD Graphics 630 [8086:5912] (rev 04)";
        assert_eq!(model_name(intel).unwrap(), "HD Graphics 630");
        let amd = "03:00.0 VGA compatible controller [0300]: Advanced Micro Devices, Inc. [AMD/ATI] Navi 23 [Radeon RX 6600] [1002:73ff] (rev c7)";
        assert_eq!(model_name(amd).unwrap(), "Radeon RX 6600");
    }

    #[test]
    fn arc_and_nvidia_names() {
        let arc = "03:00.0 VGA compatible controller [0300]: Intel Corporation Battlemage G21 [Arc B580] [8086:e20b]";
        assert_eq!(model_name(arc).unwrap(), "Arc B580");
        let rtx = "01:00.0 VGA compatible controller [0300]: NVIDIA Corporation GA106 [GeForce RTX 3060] [10de:2503] (rev a1)";
        assert_eq!(model_name(rtx).unwrap(), "GeForce RTX 3060");
    }

    #[test]
    fn matches_the_nvidia_smi_line_of_the_card() {
        let csv = "00000000:01:00.0, NVIDIA GeForce RTX 3060, 210, 3\n00000000:02:00.0, NVIDIA T400, [N/A], 0\n";
        let info = parse_smi(csv, "0000:02:00.0").unwrap();
        assert_eq!(
            (info.name.as_str(), info.freq_mhz, info.busy_percent),
            ("NVIDIA T400", None, Some(0))
        );
        assert!(parse_smi(csv, "0000:03:00.0").is_none());
    }

    #[test]
    fn reads_the_clock_of_an_xe_card() {
        let card = std::env::temp_dir().join(format!("motd-xe-{}", std::process::id()));
        let freq = card.join("device/tile0/gt0/freq0");
        fs::create_dir_all(&freq).unwrap();
        fs::write(freq.join("act_freq"), "2850\n").unwrap();
        assert_eq!(intel_clock(&card), Some(2850));
        fs::remove_dir_all(&card).unwrap();
    }

    #[test]
    fn active_amd_clock() {
        assert_eq!(amd_clock("0: 500Mhz\n1: 1200Mhz *\n2: 2044Mhz"), Some(1200));
        assert_eq!(amd_clock("0: 500Mhz"), None);
    }

    #[test]
    fn reads_an_amd_card_from_a_fake_sysfs() {
        let drm = std::env::temp_dir().join(format!("motd-drm-{}", std::process::id()));
        let device = drm.join("card1/device");
        fs::create_dir_all(&device).unwrap();
        fs::create_dir_all(drm.join("card1-HDMI-A-1")).unwrap();
        fs::write(device.join("vendor"), "0x1002\n").unwrap();
        fs::write(device.join("pp_dpm_sclk"), "0: 800Mhz *\n").unwrap();
        fs::write(device.join("gpu_busy_percent"), "7\n").unwrap();

        let found = cards(&drm);
        fs::remove_dir_all(&drm).unwrap();

        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].freq_mhz, found[0].busy_percent),
            (Some(800), Some(7))
        );
    }
}

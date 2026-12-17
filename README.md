# ubuntu-motd

A small Rust message of the day for Linux: system information, temperature, a Docker panel and
disk usage, configured with YAML files. The interface is in English or Brazilian Portuguese.

## Requirements

- Linux and Rust 1.95 or newer.
- A terminal with 24-bit color and a [Nerd Font](https://www.nerdfonts.com/) for the icons.
- Optional: `pciutils` (GPU name), `docker` with permission for your user, `nvidia-smi`.

GPUs: Intel (including Arc), AMD and NVIDIA. AMD, NVIDIA and Arc are covered by tests with
simulated data only.

## Try it

```bash
cargo build --release
./target/release/ubuntu-motd
```

Without configuration files the built-in defaults are used. To edit them:

```bash
./target/release/ubuntu-motd --init-config   # writes ~/.config/modt, never overwrites
```

## Install as the login MOTD (Debian/Ubuntu)

```bash
sudo ./target/release/ubuntu-motd --install      # shows the changes and asks first
sudo ubuntu-motd --uninstall                     # restores the backups
```

The installer puts the binary in `/usr/local/bin`, adds `/etc/update-motd.d/00-ubuntu-motd`,
disables the other MOTD scripts, empties `/etc/motd`, turns off `motd-news` and adds an SSH drop-in
(`PrintMotd no`, `PrintLastLog no`). The original files are kept in `/var/backups/ubuntu-motd`.

Try it on a disposable machine first, and keep an SSH session open until a new login works.

## Configuration

Each file in `~/.config/modt/config.d/` is a module, printed in file name order. Set
`enabled: false` to hide one.

| Module | Options |
|---|---|
| `docker` | `hide_stopped`, `main` (containers to list first), `apps` (name fragment → category) |
| `disk` | `labels` (mount point fragment → name shown) |
| `logo` | `text` |

```yaml
module_type: "disk"
enabled: true
labels:
  /mnt/data: Data
```

## Language

English by default. For Brazilian Portuguese set `language: pt-br` in `~/.config/modt/language.yml`,
or the `MOTD_LANG` variable.

## Themes

```bash
ubuntu-motd --themes                 # list, with color swatches
ubuntu-motd --theme dracula          # preview once
```

Choose one with `theme:` in `~/.config/modt/theme.yml`, or with the `MOTD_THEME` variable.

To write your own, save `~/.config/modt/themes/<name>.yml` with these nine `#rrggbb` colors:
`text`, `accent`, `ok`, `warn`, `critical`, `blue`, `teal`, `peach`, `lavender`.

Built-in palettes come from [Catppuccin](https://github.com/catppuccin/catppuccin),
[Dracula](https://github.com/dracula/dracula-theme), [Gruvbox](https://github.com/morhetz/gruvbox),
[Nord](https://github.com/nordtheme/nord) and
[Tokyo Night](https://github.com/enkia/tokyo-night-vscode-theme), all under the MIT license.

Palettes come from [Catppuccin](https://github.com/catppuccin/palette),
[Dracula](https://github.com/dracula/dracula-theme), [Gruvbox](https://github.com/morhetz/gruvbox),
[Nord](https://github.com/nordtheme/nord) and
[Tokyo Night](https://github.com/enkia/tokyo-night-vscode-theme).

# ubuntu-motd

A small Rust message of the day for Linux: system information, temperature, a Docker panel and
disk usage, configured with YAML files. The interface is in English or Brazilian Portuguese.

![ubuntu-motd with the catppuccin-mocha theme](docs/motd.png)

The picture uses mock data (see [`scripts/screenshots.sh`](scripts/screenshots.sh)); the disk line
is the container's own.

## Requirements

- Linux. Rust 1.95 or newer only to build from source.
- A terminal with 24-bit color and a [Nerd Font](https://www.nerdfonts.com/font-downloads) 3.3.0 or
  newer for the icons and the disk bar (see [Fonts](#fonts)).
- Optional: `pciutils` (GPU name), `docker` with permission for your user, `nvidia-smi`.

GPUs: Intel (including Arc), AMD and NVIDIA. AMD, NVIDIA and Arc are covered by tests with
simulated data only.

## Fonts

The Docker icons and the default disk bar are drawn with private-use glyphs, so the terminal's font
must have them. ubuntu-motd does not install or bundle any font: download one from the official
source, install it and select it in your terminal.

- **A full Nerd Font, version 3.3.0 or newer** (recommended): pick any family on the
  [Nerd Fonts download page](https://www.nerdfonts.com/font-downloads), or take the files from the
  [latest release](https://github.com/ryanoasis/nerd-fonts/releases/latest). It has both the icons
  and the bar.
- **Keep your current font and add only the symbols**, in a terminal that supports fallback fonts
  (most Linux terminals, Windows Terminal, kitty, WezTerm...): install
  [`NerdFontsSymbolsOnly.zip`](https://github.com/ryanoasis/nerd-fonts/releases/latest/download/NerdFontsSymbolsOnly.zip)
  next to it.
- **[Fira Code](https://github.com/tonsky/FiraCode#progressbars)** has the bar glyphs, but not the
  Docker icons, which still need a Nerd Font.
- **Termux** takes a single font file: copy a full Nerd Font `.ttf` to `~/.termux/font.ttf` and run
  `termux-reload-settings`.

No font change at all: set `bar_style: plain` (see [Configuration](#configuration)) for a bar that
works with any font. The Docker icons have no plain alternative yet.

## Install

Linux x86_64, prebuilt binary:

```bash
curl -fsSL https://raw.githubusercontent.com/Isa7q/modt/main/install.sh | sh
```

It puts the binary in `~/.local/bin` and then asks whether to also use it as the login MOTD, which
needs `sudo` (see [below](#install-as-the-login-motd-debianubuntu)). To choose without being asked:

```bash
curl -fsSL https://raw.githubusercontent.com/Isa7q/modt/main/install.sh | sh -s -- --user    # no root
curl -fsSL https://raw.githubusercontent.com/Isa7q/modt/main/install.sh | sh -s -- --system  # login MOTD
```

Without a terminal it installs for the user only; there, `--system` also needs `--yes`. To upgrade
a login MOTD to a new release, run the `--system` command again.

## Build from source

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
disables the other MOTD scripts (symlinked ones are removed, and `landscape-common` is told not to
display sysinfo, so an upgrade does not bring it back), empties `/etc/motd`, turns off `motd-news` and adds an SSH drop-in
(`PrintMotd no`, `PrintLastLog no`). `--uninstall` recreates the links and restores that setting.
The original files are kept in `/var/backups/ubuntu-motd`, and
a first installation that fails part of the way is undone.

Try it on a disposable machine first, and keep an SSH session open until a new login works.

## Updates

```bash
ubuntu-motd --version
ubuntu-motd --update      # downloads the latest release, checks it and replaces the binary
```

`--update` verifies the SHA-256 checksum and that the new binary runs before replacing the old
one. Use `sudo` when the binary is in `/usr/local/bin`. Prebuilt binaries are for Linux x86_64.

When a newer release exists, the MOTD ends with an "Update available" line. The latest version is
asked from GitHub in the background at most once a day and cached in `~/.cache/modt`, so the login
never waits for the network. Set `UBUNTU_MOTD_NO_UPDATE_CHECK=1` to turn the check and the line off.

## Clean screen when logging in over SSH (optional)

The MOTD never clears the screen: it only prints. If you want the login to start on an empty
terminal, that is done on the **client** (for example Termux on a phone), not on the server. Put
this in the client's `~/.zshrc` or `~/.bashrc`, listing the host names exactly as you type them
after `ssh` (they can be names from your `~/.ssh/config`):

```sh
SSH_CLEAR_HOSTS="myserver otherhost"

ssh() {
    # Only a plain `ssh HOST` typed on a terminal, with HOST listed above.
    if [ $# -ne 1 ] || [ ! -t 0 ] || [ ! -t 1 ]; then
        command ssh "$@"
        return
    fi
    case " ${SSH_CLEAR_HOSTS:-} " in
        *" $1 "*) ;;
        *)
            command ssh "$@"
            return
            ;;
    esac
    printf '\033[H\033[2J'
    command ssh "$1"
    _ssh_rc=$?
    # A remote program (vim, tmux, htop) or a dropped connection can leave mouse tracking on,
    # and the terminal then prints codes such as `64;73;26M`: turn it off.
    printf '\033[?1000l\033[?1002l\033[?1003l\033[?1004l\033[?1005l\033[?1006l\033[?1015l'
    # 255 means ssh itself failed: keep its error message on screen.
    [ "$_ssh_rc" -eq 255 ] || printf '\033[H\033[2J'
    return "$_ssh_rc"
}
```

It clears the screen before the login and again when you log out, and turns off the terminal's
mouse and focus reporting after the session. Options, remote commands, other hosts, scripts and
pipes are left alone. It needs no `clear` binary and was checked in bash, zsh and dash; it does
not work in fish, which has a different syntax.

If your screen is cleared before the SSH login and you did not set this up, look for a `clear` in
the client's rc files: `grep -nE 'clear|ssh' ~/.zshrc ~/.bashrc ~/.ssh/config`.

## Configuration

Each file in `~/.config/modt/config.d/` is a module, printed in file name order. Set
`enabled: false` to hide one.

| Module | Options |
|---|---|
| `docker` | `hide_stopped`, `main` (containers to list first), `apps` (name fragment → category) |
| `disk` | `labels` (mount point fragment → name shown), `bar_style` (`nerd` or `plain`) |
| `logo` | `text` |

```yaml
module_type: "disk"
enabled: true
bar_style: nerd   # or plain
labels:
  /mnt/data: Data
```

### Disk bar without a Nerd Font

The default disk bar (`bar_style: nerd`) uses the progress-bar glyphs `U+EE00` to `U+EE05`, with
end caps. They are not specific to Nerd Fonts: Fira Code introduced them as a
[convention](https://github.com/tonsky/FiraCode#progressbars) and some other fonts followed. Fonts
known to have them:

- Fira Code (checked in 6.2)
- Nerd Fonts 3.3.0 (November 2024) or newer (checked in the font files: 3.2.1 has none of them,
  3.3.0 has all twelve, `U+EE00` to `U+EE0B`)
- Iosevka 11.2.0, JuliaMono 0.045 and SFMono Square 3.4.0 or newer (from the Fira Code list, not
  checked here)

A font without them, including a Nerd Font older than 3.3.0, still shows every icon correctly,
including the Docker ones, but draws this bar as `�` or empty boxes. A program cannot ask the
terminal whether the font has them.

Either update the font, or set `bar_style: plain` in `~/.config/modt/config.d/03-disk.yml` to draw
the bar with ordinary box-drawing characters (`━` and `─`) that every monospace font has. To check
a terminal, print a bar piece next to an icon: `printf '\uee03\uee04\uee01\uee02  \uf008\n'`. If
the icon shows and the bar does not, the font lacks the progress-bar glyphs.

The Docker panel icons need a Nerd Font and have no plain alternative yet.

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

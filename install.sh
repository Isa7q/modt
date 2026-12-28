#!/bin/sh
# Downloads the latest release of ubuntu-motd, checks it, puts it in ~/.local/bin and, if wanted,
# makes it the login MOTD.
#
#   sh install.sh             asks which of the two, on a terminal
#   sh install.sh --user      only this user; needs no root
#   sh install.sh --system    also the login MOTD (uses sudo); add --yes to skip the confirmation
#
# Set BIN_DIR to download somewhere else.
set -eu

has_terminal() {
    (: </dev/tty) 2>/dev/null
}

system_install() {
    binary=$1
    shift
    if [ "$(id -u)" -ne 0 ]; then
        set -- "$binary" --install "$@"
        binary=sudo
    else
        set -- --install "$@"
    fi
    # The script itself may be arriving on stdin, so the confirmation is read from the terminal.
    if has_terminal; then
        "$binary" "$@" </dev/tty
    else
        "$binary" "$@"
    fi
}

main() {
    mode=ask
    yes=
    for option in "$@"; do
        case $option in
            --user) mode=user ;;
            --system) mode=system ;;
            --yes) yes=--yes ;;
            *)
                echo "Usage: install.sh [--user | --system [--yes]]" >&2
                exit 2
                ;;
        esac
    done
    if [ "$mode" = system ] && [ -z "$yes" ] && ! has_terminal; then
        echo "No terminal to confirm on: add --yes." >&2
        exit 2
    fi
    if [ "$(uname -s)-$(uname -m)" != "Linux-x86_64" ]; then
        echo "Prebuilt binaries are for Linux x86_64; build from source instead." >&2
        exit 1
    fi
    archive=ubuntu-motd-x86_64-linux.tar.gz
    base=https://github.com/Isa7q/modt/releases/latest/download
    dir=$(mktemp -d)
    trap 'rm -rf "$dir"' EXIT

    curl -fsSL "$base/$archive" -o "$dir/$archive"
    curl -fsSL "$base/$archive.sha256" -o "$dir/$archive.sha256"
    (cd "$dir" && sha256sum -c --quiet "$archive.sha256")
    tar -xzf "$dir/$archive" -C "$dir" ubuntu-motd

    bin=${BIN_DIR:-$HOME/.local/bin}
    mkdir -p "$bin"
    install -m755 "$dir/ubuntu-motd" "$bin/ubuntu-motd"
    echo "Installed $bin/ubuntu-motd"

    if [ "$mode" = ask ] && has_terminal; then
        printf 'Also use it as the login MOTD? This needs sudo. [y/N] ' >/dev/tty
        answer=
        read -r answer </dev/tty || true
        case $answer in
            [Yy] | [Yy][Ee][Ss]) mode=system ;;
        esac
    fi
    if [ "$mode" = system ]; then
        system_install "$bin/ubuntu-motd" ${yes:+"$yes"}
    else
        echo "Try it:                 $bin/ubuntu-motd"
        echo "Use as the login MOTD:  sudo $bin/ubuntu-motd --install"
    fi
}

# The call is last, so a download cut short runs nothing.
main "$@"

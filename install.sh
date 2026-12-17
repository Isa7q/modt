#!/bin/sh
# Downloads the latest release of ubuntu-motd, checks it and puts it in ~/.local/bin.
# Needs no root; set BIN_DIR to install somewhere else.
set -eu

main() {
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
    echo "Try it:                 $bin/ubuntu-motd"
    echo "Use as the login MOTD:  sudo $bin/ubuntu-motd --install"
}

# The call is last, so a download cut short runs nothing.
main

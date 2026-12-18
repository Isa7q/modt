#!/bin/sh
# Regenerates docs/motd.png with mock data, in a throwaway Ubuntu container.
# Run it by hand when the look changes in a big way (new panels, theme or layout), after the
# release that contains the change: it renders the latest release, not the working tree.
#
#   scripts/screenshots.sh                    # default theme
#   MOTD_THEME=nord scripts/screenshots.sh   # another theme (see `ubuntu-motd --themes`)
# The variable is not called THEME because `freeze` reads that one for its own colors.
set -eu
cd "$(dirname "$0")/.."
mkdir -p docs
# SYS_ADMIN: the script mounts fake /proc and /sys files inside the container's own namespace.
docker run --rm --memory 1g --cpus 1 --hostname atlas \
    --cap-add SYS_ADMIN --security-opt seccomp=unconfined --security-opt apparmor=unconfined \
    -e MOTD_THEME="${MOTD_THEME:-catppuccin-mocha}" ubuntu:24.04 bash -c "$(cat scripts/screenshot-inner.sh)" \
    | tar -x -C docs motd.png
chmod 644 docs/motd.png
echo "docs/motd.png updated"

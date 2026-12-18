#!/bin/bash
# Runs inside the container started by scripts/screenshots.sh. Everything the MOTD shows comes
# from mock data, so the picture shows the layout without anything from a real machine.
# Logs go to stderr; stdout carries the PNG.
exec 3>&1 1>&2
set -eu
export DEBIAN_FRONTEND=noninteractive
FREEZE=0.2.2
NERD_FONTS=v3.5.1
MOTD_THEME=${MOTD_THEME:-catppuccin-mocha}

apt-get update -qq >/dev/null
# librsvg2-bin: `freeze` turns its SVG into a PNG with rsvg-convert and, without it, writes a
# blank PNG without any error.
apt-get install -y -qq --no-install-recommends curl ca-certificates xz-utils fontconfig \
    util-linux librsvg2-bin >/dev/null

mkdir -p /tmp/w /usr/share/fonts/nerd && cd /tmp/w
curl -fsSL "https://github.com/charmbracelet/freeze/releases/download/v$FREEZE/freeze_${FREEZE}_Linux_x86_64.tar.gz" | tar -xz
find . -name freeze -type f -exec cp {} /usr/local/bin/ \;
curl -fsSL "https://github.com/ryanoasis/nerd-fonts/releases/download/$NERD_FONTS/JetBrainsMono.tar.xz" \
    | tar -xJ -C /usr/share/fonts/nerd
fc-cache -f >/dev/null
font=/usr/share/fonts/nerd/JetBrainsMonoNerdFontMono-Regular.ttf

curl -fsSL https://raw.githubusercontent.com/Isa7q/modt/main/install.sh | BIN_DIR=/usr/local/bin sh >/dev/null
ubuntu-motd --version

# --- mock data -------------------------------------------------------------------------------
cat > /usr/local/bin/docker <<'EOF'
#!/bin/sh
printf 'jellyfin\tUp 3 days (healthy)\trunning\n'
printf 'navidrome\tUp 3 days (healthy)\trunning\n'
printf 'sonarr\tUp 3 days (healthy)\trunning\n'
printf 'radarr\tUp 3 days (healthy)\trunning\n'
printf 'prowlarr\tUp 3 days\trunning\n'
printf 'qbittorrent\tUp 2 days (healthy)\trunning\n'
printf 'slskd\tUp 2 days\trunning\n'
printf 'nginx\tUp 3 days (healthy)\trunning\n'
printf 'pihole\tUp 3 days (healthy)\trunning\n'
printf 'mariadb\tUp 3 days (healthy)\trunning\n'
printf 'bazarr\tUp 2 hours (unhealthy)\trunning\n'
printf 'adminer\tExited (0) 5 days ago\texited\n'
EOF
cat > /usr/local/bin/lspci <<'EOF'
#!/bin/sh
echo "00:02.0 VGA compatible controller [0300]: Intel Corporation UHD Graphics 630 [8086:3e92] (rev 00)"
EOF
chmod +x /usr/local/bin/docker /usr/local/bin/lspci

mkdir -p /tmp/fake/hwmon0 /tmp/fake/drm/card0/device
echo "432000.00 1700000.00" > /tmp/fake/uptime
echo "0.42 0.38 0.35 2/312 4821" > /tmp/fake/loadavg
printf 'MemTotal:       16384000 kB\nMemFree:         2048000 kB\nMemAvailable:    9830400 kB\nBuffers:          512000 kB\nCached:          6144000 kB\nSwapTotal:             0 kB\nSwapFree:              0 kB\n' > /tmp/fake/meminfo
for i in 0 1 2 3 4 5; do
    printf 'processor\t: %s\nvendor_id\t: GenuineIntel\nmodel name\t: Intel(R) Core(TM) i5-8400 CPU @ 2.80GHz\ncpu MHz\t\t: 2800.000\ncpu cores\t: 6\n\n' "$i"
done > /tmp/fake/cpuinfo
echo coretemp > /tmp/fake/hwmon0/name
echo "Package id 0" > /tmp/fake/hwmon0/temp1_label
echo 47000 > /tmp/fake/hwmon0/temp1_input
echo 0x8086 > /tmp/fake/drm/card0/device/vendor
echo 350 > /tmp/fake/drm/card0/gt_cur_freq_mhz
# Disks are not mocked: `sysinfo` lists only real block devices, which would need `--privileged`.
# The panel shows the container's own `/`, so its numbers change from run to run.

cat > /tmp/w/render.sh <<'EOF'
set -eu
umount /etc/resolv.conf /etc/hosts /etc/hostname 2>/dev/null || true
for f in uptime loadavg meminfo cpuinfo; do mount --bind /tmp/fake/$f /proc/$f; done
mount -t tmpfs tmpfs /sys/class/hwmon;  cp -r /tmp/fake/hwmon0 /sys/class/hwmon/
mount -t tmpfs tmpfs /sys/class/thermal
mount -t tmpfs tmpfs /sys/class/drm;    cp -r /tmp/fake/drm/card0 /sys/class/drm/
export HOME=/home/demo UBUNTU_MOTD_NO_UPDATE_CHECK=1 COLORTERM=truecolor TERM=xterm-256color LANG=C.UTF-8 USER=demo
ubuntu-motd --theme "$MOTD_THEME" > /tmp/w/motd.ansi
EOF
useradd -m demo
MOTD_THEME=$MOTD_THEME unshare -m --uts bash -c 'hostname atlas; bash /tmp/w/render.sh'

echo "-- text of the screenshot:"
sed 's/\x1b\[[0-9;]*m//g' /tmp/w/motd.ansi

# The first line of the MOTD is blank; the picture starts at the first panel.
last=$(grep -n . /tmp/w/motd.ansi | tail -1 | cut -d: -f1)
freeze /tmp/w/motd.ansi --lines "2,$last" --language ansi --font.family "JetBrainsMono Nerd Font Mono" --font.file "$font" \
    --font.size 14 --line-height 1.3 --padding 24,28 --margin 0 --background "#1e1e2e" \
    --window --border.radius 10 --shadow.blur 0 -o /tmp/w/motd.png
tar -C /tmp/w -cf - motd.png >&3

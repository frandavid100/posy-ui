#!/usr/bin/env bash
# Usa lo ya compilado con la plataforma de GNOME que llevan los Flatpak de las apps.
#   gnome.sh instalar          la descarga
#   gnome.sh pruebas           pasa ahí todas las pruebas
#   gnome.sh usar PROGRAMA...  abre ahí un programa
set -euo pipefail
version=${GNOME:-51}
work=${RUNNER_TEMP:-/tmp}/gnome-$version
root=$(cd "$(dirname "$0")/.." && pwd)
run() {
  flatpak build --share=ipc --socket=x11 --nosocket=wayland --filesystem="$root" \
    --env=GSK_RENDERER=cairo --env=GDK_BACKEND=x11 --env=LC_ALL=C.UTF-8 --env=LANGUAGE="${LANGUAGE:-}" \
    "$work" sh -c 'cd "$1"; shift; exec "$@"' sh "$root" "$@"
}
case $1 in
  instalar)
    sudo sysctl -qw kernel.apparmor_restrict_unprivileged_userns=0
    flatpak --user remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
    flatpak --user install -y --noninteractive flathub "org.gnome.Platform//$version"
    flatpak build-init "$work" io.github.frandavid100.posy.pruebas org.gnome.Platform org.gnome.Platform "$version"
    ;;
  pruebas)
    export -f run
    export work root
    cargo test --locked --no-run --message-format=json | jq -r 'select(.profile.test and .executable) | .executable' > "$work.txt"
    test -s "$work.txt"
    failed=0
    while read -r test; do
      echo "== $(basename "$test")"
      xvfb-run -a bash -c 'run "$0"' "$test" < /dev/null || failed=1
    done < "$work.txt"
    exit $failed
    ;;
  usar) shift; run "$@" ;;
esac

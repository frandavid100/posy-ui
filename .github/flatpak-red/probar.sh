#!/usr/bin/env bash
# Qué funciona dentro de Flatpak para que una app sin red llegue a un servicio. Va dentro de dbus-run-session.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); work=$(mktemp -d); v=51; name=io.github.frandavid100.PosyPrueba
build() { # id guion permisos...
  local id=$1 script=$2; shift 2
  flatpak build-init "$work/$id" "$id" org.gnome.Platform org.gnome.Platform $v
  install -Dm755 "$here/$script" "$work/$id/files/bin/$script"
  if [ "$id" = $name ]; then
    mkdir -p "$work/$id/files/share/dbus-1/services"
    printf '[D-BUS Service]\nName=%s\nExec=python3 /app/bin/ayudante.py\n' $name > "$work/$id/files/share/dbus-1/services/$name.service"
  fi
  flatpak build-finish "$work/$id" --command=python3 "$@"
  flatpak build-export "$work/repo" "$work/$id" >/dev/null
}
build $name ayudante.py --share=network
build io.github.frandavid100.PruebaSin cliente.py
build io.github.frandavid100.PruebaCon cliente.py --talk-name=$name
flatpak --user remote-add --no-gpg-verify prueba "$work/repo"
flatpak --user install -y --noninteractive prueba io.github.frandavid100.PruebaSin io.github.frandavid100.PruebaCon >/dev/null
python3 -m http.server 8123 --directory "$work" >/dev/null 2>&1 & trap 'kill %1' EXIT; sleep 1
go() { timeout 40 flatpak run "$1" /app/bin/cliente.py "${@:2}" 2>&1 | tee -a "$work/todo.txt" | grep RESULTADO || tail -5 "$work/todo.txt"; }
echo "== Sin permisos, sin programa auxiliar"; go io.github.frandavid100.PruebaSin directo ayudante subsandbox info
echo "== Con permiso para llamar al auxiliar, sin instalarlo"; go io.github.frandavid100.PruebaCon directo ayudante
flatpak --user install -y --noninteractive prueba $name >/dev/null
gdbus call --session -d org.freedesktop.DBus -o / -m org.freedesktop.DBus.ReloadConfig >/dev/null
echo "== Con el auxiliar instalado"; go io.github.frandavid100.PruebaCon directo ayudante info; go io.github.frandavid100.PruebaSin ayudante
flatpak ps || true
echo "== Permiso dado por el usuario"; flatpak override --user --share=network io.github.frandavid100.PruebaSin; go io.github.frandavid100.PruebaSin directo info
flatpak override --user --unshare=network io.github.frandavid100.PruebaSin; echo "== Y quitado"; go io.github.frandavid100.PruebaSin directo info

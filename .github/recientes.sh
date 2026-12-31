#!/usr/bin/env bash
# Un reciente abierto en un Flatpak, ¿sigue ahí en otra sesión?
set -uo pipefail
id=io.github.frandavid100.posy.recent
work=$PWD/salida; files=$HOME/Documentos; mkdir -p "$work" "$files"
if [ "${1:-}" = "" ]; then
  flatpak build-init /tmp/app $id org.gnome.Platform org.gnome.Platform 51
  install -D target/debug/examples/recent /tmp/app/files/bin/recent
  flatpak build-finish --command=recent --socket=x11 --share=ipc /tmp/app
  flatpak build-export /tmp/repo /tmp/app && flatpak --user install -y --noninteractive /tmp/repo $id
  for f in elegido desde-archivos fijado; do echo "contenido de $f" > "$files/$f.txt"; done
  mkdir -p ~/.config/xdg-desktop-portal; printf '[preferred]\ndefault=gtk\n' > ~/.config/xdg-desktop-portal/portals.conf
  flatpak --version; dpkg -s xdg-desktop-portal | grep Version
  export XDG_RUNTIME_DIR=/run/user/$(id -u); sudo mkdir -p $XDG_RUNTIME_DIR; sudo chown $(id -u) $XDG_RUNTIME_DIR; chmod 700 $XDG_RUNTIME_DIR
  for session in uno dos; do
    echo "=== sesión $session"
    timeout 90 xvfb-run -a -s '-screen 0 1200x900x24' dbus-run-session -- bash "$0" $session
    sleep 3; pgrep -a xdg-; fusermount3 -uz $XDG_RUNTIME_DIR/doc 2>/dev/null; sleep 1
  done
  exit
fi
export GSK_RENDERER=cairo
dbus-update-activation-environment DISPLAY XDG_RUNTIME_DIR
openbox >/dev/null 2>&1 &
run() { timeout 25 flatpak run --env=GSK_RENDERER=cairo "$@" 2>&1 | grep -E "^(reciente|apuntado|fijado|error)"; }
if [ $1 = uno ]; then
  run --env=ELEGIR=1 $id & P=$!
  sleep 7; import -window root "$work/dialogo.png"
  xdotool key ctrl+l; sleep 1; xdotool type "$files/elegido.txt"; sleep 1; import -window root "$work/dialogo2.png"; xdotool key Return; wait $P
  run --file-forwarding $id @@u "file://$files/desde-archivos.txt" @@
  run --env=FIJAR=1 --file-forwarding $id @@u "file://$files/fijado.txt" @@
fi
echo "-- lista"; run $id
echo "-- portal"; flatpak documents --columns=id,path,permissions

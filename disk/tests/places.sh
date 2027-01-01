#!/bin/bash
# Prueba a guardar en discos y carpetas de verdad: con sitio y sin él, en carpetas protegidas, con un
# grupo ajeno y con enlaces duros. Uso: sudo disk/tests/places.sh PRUEBA [red]
# PRUEBA es el ejecutable de `cargo test -p posy-disk --test places --no-run`. Con `red`, además Samba
# y SFTP montados por GNOME, sueltos y a través del portal de Flatpak; pide gvfs-fuse, gvfs-backends,
# samba, openssh-server, xdg-desktop-portal y python3-gi. Solo toca una carpeta temporal y un
# usuario que crea y borra: ssh mira la carpeta que tenga en el sistema.
set -eu
prueba=$(realpath "$1") usuario=posy-$$ red=${2:-}
base=$(mktemp -d /tmp/posy-places.XXXX)
useradd -M -d "$base/casa" -p '*' "$usuario"
uid=$(id -u "$usuario") gid=$(id -g "$usuario")
chmod 755 "$base"
cp "$prueba" "$base/prueba"
mal=0
procesos=()
fin() {
  [ -e "$base/smb/smbd.pid" ] && procesos+=("$(cat "$base/smb/smbd.pid")")
  for p in "${procesos[@]}"; do kill "$p" 2>/dev/null || true; done
  sleep 0.5
  for m in $(awk -v b="$base" 'index($2, b) == 1 {print $2}' /proc/mounts | sort -r); do umount -l "$m"; done
  rm -rf --one-file-system "$base"
  userdel -f "$usuario" 2>/dev/null || true
}
trap fin EXIT
como() { setpriv --reuid="$uid" --regid="$gid" --clear-groups env HOME="$base/casa" XDG_RUNTIME_DIR="$base/run" "$@"; }

# Los cuatro casos, en la carpeta $1.
casos() {
  for c in normal protegida grupo nombres; do
    mkdir -p "$1/$c"
    head -c 40000 /dev/zero | tr '\0' o >"$1/$c/a"
  done
  ln "$1/nombres/a" "$1/nombres/b"
  chown -R "$uid:$gid" "$1"
  chmod 555 "$1/protegida"
  chgrp 0 "$1/grupo/a"
  chmod 660 "$1/grupo/a"
}
probar() { # título, carpeta, y variables
  echo "== $1"
  como env POSY_PLACE="$2" "${@:3}" "$base/prueba" --ignored --exact place --nocapture 2>&1 | grep -vE '^$|^running|^test result: ok|^test place' || true
  [ "${PIPESTATUS[0]}" = 0 ] || { mal=1; echo "FALLA: $1"; }
}
llenar() { como dd if=/dev/zero of="$1/normal/.relleno" bs=64k 2>/dev/null || true; como dd if=/dev/zero of="$1/normal/.relleno2" bs=1k 2>/dev/null || true; sync -f "$1"; }

install -d -o "$uid" -g "$gid" -m 700 "$base/casa" "$base/run"
for tipo in tmpfs ext4 btrfs xfs vfat; do
  disco="$base/$tipo"
  mkdir "$disco"
  if [ $tipo = tmpfs ]; then
    mount -t tmpfs -o size=4m tmpfs "$disco"
  else
    declare -A mb=([ext4]=24 [btrfs]=128 [xfs]=320 [vfat]=24)
    truncate -s "${mb[$tipo]}M" "$base/$tipo.img"
    mkfs.$tipo "$base/$tipo.img" >/dev/null 2>&1 || { echo "-- $tipo: falta mkfs"; continue; }
    opciones=loop
    [ $tipo = vfat ] && opciones="loop,uid=$uid,gid=$gid"
    mount -o $opciones "$base/$tipo.img" "$disco" || { echo "-- $tipo: no se puede montar"; continue; }
  fi
  if [ $tipo = vfat ]; then
    # Sin dueños, permisos ni enlaces.
    mkdir "$disco/normal"
    head -c 40000 /dev/zero | tr '\0' o >"$disco/normal/a"
  else
    casos "$disco"
  fi
  probar "$tipo" "$disco"
  for f in "$disco"/*/a; do head -c 40000 /dev/zero | tr '\0' o | dd of="$f" conv=notrunc 2>/dev/null; done
  llenar "$disco"
  probar "$tipo lleno" "$disco" POSY_FULL=1
  umount "$disco"
done
[ -z "$red" ] && exit $mal

# Un disco pequeño, servido por Samba y por SFTP en esta misma máquina.
serv="$base/servido"
mkdir "$serv"
mount -t tmpfs -o size=4m tmpfs "$serv"
cat >"$base/smb.conf" <<FIN
[global]
  smb ports = 1445
  private dir = $base/smb
  lock directory = $base/smb
  state directory = $base/smb
  cache directory = $base/smb
  pid directory = $base/smb
  ncalrpc dir = $base/smb/rpc
  log file = $base/smb/log
  disable spoolss = yes
  load printers = no
[posy]
  path = $serv
  read only = no
FIN
mkdir "$base/smb"
printf 'x\nx\n' | smbpasswd -c "$base/smb.conf" -a -s "$usuario" >/dev/null
# Aparte: al parar, smbd para también a todo su grupo.
setsid smbd -D -s "$base/smb.conf"
ssh-keygen -q -t ed25519 -N '' -f "$base/host"
como mkdir -m 700 "$base/casa/.ssh"
como ssh-keygen -q -t ed25519 -N '' -f "$base/casa/.ssh/id_ed25519"
cp "$base/casa/.ssh/id_ed25519.pub" "$base/claves"
mkdir -p /run/sshd
/usr/sbin/sshd -D -p 1022 -h "$base/host" -o AuthorizedKeysFile="$base/claves" -o StrictModes=no -o PidFile=none -o UsePAM=no -o Subsystem="sftp internal-sftp" >"$base/sshd.log" 2>&1 & procesos+=($!)
echo "[localhost]:1022 $(cut -d' ' -f1,2 "$base/host.pub")" | como tee "$base/casa/.ssh/known_hosts" >/dev/null
sleep 1
export posy_base="$base" posy_usuario="$usuario"
cat >"$base/sesion.sh" <<'FIN'
# Dentro de la sesión del usuario: monta las dos y las enseña en $XDG_RUNTIME_DIR/gvfs.
mkdir -p "$XDG_RUNTIME_DIR/gvfs"
/usr/libexec/gvfsd --no-fuse & sleep 0.5
/usr/libexec/gvfsd-fuse "$XDG_RUNTIME_DIR/gvfs" -f & sleep 1
/usr/libexec/xdg-document-portal & sleep 1
printf "WORKGROUP\nx\n" | gio mount "smb://$posy_usuario@localhost:1445/posy/" || echo "-- no se monta Samba"
gio mount "sftp://$posy_usuario@localhost:1022/" </dev/null || echo "-- no se monta SFTP"
ls "$XDG_RUNTIME_DIR/gvfs"
touch "$posy_base/run/lista"
sleep 600
FIN
como env posy_base="$base" posy_usuario="$usuario" dbus-run-session -- bash -c 'echo "$DBUS_SESSION_BUS_ADDRESS" >"$XDG_RUNTIME_DIR/bus-direccion"; exec bash '"$base/sesion.sh" >"$base/run/sesion.log" 2>&1 & procesos+=($!)
for _ in $(seq 60); do [ -e "$base/run/lista" ] && break; sleep 0.25; done
cat "$base/run/sesion.log"
bus=$(cat "$base/run/bus-direccion")

# Pide al portal cada archivo, como hace el diálogo de Flatpak, y deja en $2 enlaces a sus carpetas.
cat >"$base/portal.py" <<'FIN'
import os, sys
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib
origen, destino = sys.argv[1:]
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
def llama(metodo, *resto):
    return bus.call_with_unix_fd_list_sync("org.freedesktop.portal.Documents", "/org/freedesktop/portal/documents", "org.freedesktop.portal.Documents", metodo, *resto)
donde = bytes(llama("GetMountPoint", None, None, 0, -1, None, None)[0].unpack()[0]).rstrip(b"\0").decode()
os.makedirs(destino, exist_ok=True)
for caso in sorted(os.listdir(origen)):
    fds = Gio.UnixFDList.new()
    n = fds.append(os.open(f"{origen}/{caso}/a", os.O_PATH))
    clave = llama("Add", GLib.Variant("(hbb)", (n, False, False)), None, 0, -1, fds, None)[0].unpack()[0]
    enlace = f"{destino}/{caso}"
    if os.path.islink(enlace): os.unlink(enlace)
    os.symlink(f"{donde}/{clave}", enlace)
FIN
preparar() { rm -rf "$serv"/*; casos "$serv"; }
for lleno in "" 1; do
  for tipo in smb sftp; do
    carpeta=$(como bash -c "echo $base/run/gvfs/$tipo*") # Solo el usuario ve lo que hay.
    [[ $carpeta = *\* ]] && { mal=1; echo "FALLA: no está montado $tipo"; continue; }
    [ $tipo = sftp ] && carpeta="$carpeta$serv"
    for via in directa portal; do
      preparar
      [ -n "$lleno" ] && llenar "$serv"
      sleep 2 # GVfs recuerda un momento lo que había.
      donde=$carpeta
      if [ $via = portal ]; then
        donde="$base/run/por-$tipo$lleno"
        como env DBUS_SESSION_BUS_ADDRESS="$bus" "${PYTHON:-/usr/bin/python3}" "$base/portal.py" "$carpeta" "$donde" || { mal=1; continue; }
      fi
      niega=; [ $tipo = sftp ] && niega=protegida
      probar "$tipo, $via${lleno:+, lleno}" "$donde" ${lleno:+POSY_FULL=1} POSY_REFUSES=$niega
      # Lo que queda en la carpeta de verdad, aunque por el portal no se vea.
      sobra=$(find "$serv" -type f ! -name a ! -name b ! -name '.relleno*')
      [ -z "$sobra" ] || { mal=1; echo "FALLA: sobra $sobra"; }
    done
  done
done
exit $mal

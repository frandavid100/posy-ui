#!/usr/bin/env bash
# Ejecuta lo que se le dé con un llavero de GNOME nuevo y vacío, sin tocar el del usuario.
#   ai/tests/keyring.sh cargo test -p posy-ai --test keys -- --ignored saving
set -euo pipefail
home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
export XDG_DATA_HOME=$home/data XDG_RUNTIME_DIR=$home/run
mkdir -p "$XDG_DATA_HOME" -m 700 "$XDG_RUNTIME_DIR"
dbus-run-session -- bash -c 'printf prueba | gnome-keyring-daemon --unlock --components=secrets >/dev/null; "$@"' _ "$@"

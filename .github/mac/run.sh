# Actualiza la app de prueba de la 1.0 a la 2.0 como lo haría una persona, y apunta qué pasa.
#   run.sh directo|lanzador
KIND=$1; OUT=$PWD/mac-out; W=/tmp/prueba; rm -rf "$OUT" $W; mkdir -p "$OUT" $W/{1,2,bueno,malo,sp,sitio}
L=$OUT/salida.txt; ID=io.github.frandavid100.posy.updates; APP=/Applications/Nota.app
say() { echo "== $*" | tee -a "$L"; }
note() { "$@" 2>&1 | tee -a "$L"; }
shot() { screencapture -x "$OUT/$1.png"; }
key() { /tmp/drive "key $1"; sleep "${2:-2}"; }
version() { defaults read $APP/Contents/Info.plist CFBundleVersion; }
pids() { pgrep -f "$APP/Contents/MacOS" | tr '\n' ' '; }
state() { say "$1: en disco $(version); procesos $(pids)"; note sh -c "ps -axo pid,ppid,command | grep -i 'Nota.app\|Autoupdate\|Updater.app' | grep -v grep"; }
main_pid() { pgrep -f "$APP/Contents/MacOS/nota-bin" || pgrep -f "$APP/Contents/MacOS/nota"; }
start() { open $APP --stdout "$OUT/$1.txt" --stderr "$OUT/$1.txt" --args "${@:2}" & for _ in $(seq 60); do [ -n "$(main_pid)" ] && break; sleep 0.5; done; sleep 22; }
front() { note /tmp/drive "front $(main_pid | tail -1)"; }
finish() { pkill -f Nota.app/Contents/MacOS; sleep 2; pkill -f 'Sparkle.*Autoupdate|Updater.app'; rm -rf ~/Library/Caches/$ID; sleep 1; }
serve() { rm -rf $W/sitio; cp -R $W/$1 $W/sitio; }

say "sistema"; note sw_vers; note csrutil status; note sudo spctl --global-enable; note spctl --status
# En español, como lo vería David.
defaults write -g AppleLanguages -array es-ES; defaults write -g AppleLocale es_ES
launchctl setenv LANG es_ES.UTF-8; launchctl setenv LANGUAGE es
swiftc -O .github/mac/drive.swift -o /tmp/drive || exit 1
curl -sSL -o $W/sparkle.tar.xz https://github.com/sparkle-project/Sparkle/releases/download/2.11.2/Sparkle-2.11.2.tar.xz
echo "5bf1bedbee125ed4de7fa2499969976ba5bd8e2a5bd0c2e3a6ad8757178ac528  $W/sparkle.tar.xz" | shasum -a 256 -c - || exit 1
tar xf $W/sparkle.tar.xz -C $W/sp

# Clave de usar y tirar: nace y muere en esta máquina, y no se escribe en ningún registro.
SSL=$(brew --prefix openssl@3)/bin/openssl
(umask 077; $SSL genpkey -algorithm ed25519 -outform DER -out $W/k.der; tail -c 32 $W/k.der | base64 > $W/clave)
PUBLIC=$($SSL pkey -inform DER -in $W/k.der -pubout -outform DER | tail -c 32 | base64)

for v in 1 2; do
  DEMO_VERSION=$v.0 cargo build -q --locked --example updates || exit 1
  strip -o $W/nota-$v target/debug/examples/updates
  python3 .github/mac/package.py $W/nota-$v $v.0 $W/sp "$PUBLIC" $W/$v "$KIND" >> $W/paquete.txt 2>&1 || { cat $W/paquete.txt; exit 1; }
  ditto -c -k --sequesterRsrc --keepParent $W/$v/Nota.app $W/bueno/Nota-$v.0.zip
done
echo '<h3>Novedades de la 2.0</h3><ul><li>La app se actualiza desde dentro.</li><li>Pregunta antes por los cambios sin guardar.</li></ul>' > $W/bueno/Nota-2.0.html
cp $W/bueno/Nota-2.0.* $W/malo
for d in bueno malo; do note $W/sp/bin/generate_appcast --ed-key-file $W/clave --embed-release-notes --download-url-prefix http://localhost:8123/ $W/$d; done
# La descarga cambiada por otro: un byte distinto en mitad del ZIP.
python3 - $W/malo/Nota-2.0.zip <<'P'
import sys
p = sys.argv[1]; b = bytearray(open(p, "rb").read()); b[len(b) // 2] ^= 255; open(p, "wb").write(b)
P
cp $W/bueno/appcast.xml "$OUT/appcast.xml"
say "tamaños en KB"; note du -sk $W/1/Nota.app/Contents/Frameworks/Sparkle.framework; note ls -l $W/bueno
ditto -c -k $W/1/Nota.app/Contents/Frameworks/Sparkle.framework $W/marco.zip; note ls -l $W/marco.zip

sudo pkill -f servidor.py; sleep 1
cat > $W/servidor.py <<'P'
import functools, http.server, socketserver
socketserver.TCPServer.allow_reuse_address = True
http = functools.partial(http.server.SimpleHTTPRequestHandler, directory="/tmp/prueba/sitio")
socketserver.ThreadingTCPServer(("127.0.0.1", 8123), http).serve_forever()
P
# Como root, macOS no pregunta por la red local.
(sudo python3 $W/servidor.py 2>> "$OUT/servidor.txt" &)

# Como la deja Finder al arrastrarla a Aplicaciones, y macOS tras «Abrir igualmente».
moved() { rm -rf $APP; ditto $W/1/Nota.app $APP; xattr -w -r com.apple.quarantine "01c1;$(printf %x $(date +%s));Safari;" $APP; }
moved
defaults delete $ID 2>/dev/null

say "1. Aviso al abrir, sin pedirlo"; serve malo; defaults write $ID SUHasLaunchedBefore -bool true; start 1-aviso; sleep 5; shot 1-aviso; open -a Finder; sleep 3; open $APP; sleep 5; shot 1b-al-volver; state "tras abrir"
finish; say "2. Descarga alterada"; defaults write $ID SULastCheckTime -date "$(date -u '+%Y-%m-%d %H:%M:%S +0000')"
start 2-alterada; front; key "32 cmd" 10; key 36 10; shot 2-alterada; state "tras la descarga alterada"; finish

say "3. Preferencias"; serve bueno; : > "$OUT/servidor.txt"; start 3-ajuste; front; key "43 cmd" 3; shot 3-ajuste; key 49 2; defaults read $ID SUEnableAutomaticChecks || { key 48 1; key 49 2; }; shot 3b-ajuste-quitado
note defaults read $ID; finish
defaults delete $ID SULastCheckTime; start 3c; say "peticiones con la búsqueda quitada: $(grep -c GET "$OUT/servidor.txt")"; finish
defaults write $ID SUEnableAutomaticChecks -bool true; defaults write $ID SULastCheckTime -date "$(date -u '+%Y-%m-%d %H:%M:%S +0000')"

say "4. Actualizar con cambios sin guardar"; start 4-cambios --cambios; front; key "32 cmd" 12; shot 4a-nueva-version; key 36 8; shot 4b-lista
key 36 5; shot 4c-pregunta; state "con la pregunta en pantalla"
# «Cancelar», con la ventana donde siempre sale en estas máquinas.
/tmp/drive "click 511 466"; sleep 4; shot 4d-cancelada; state "tras cancelar"
front; key "32 cmd" 8; shot 4e-otra-vez; state "al volver a pedirla"
key 36 6; shot 4f-otra-vez; state "tras aceptar otra vez"
key "12 cmd" 5; shot 4g-salir; key 36 12; shot 5-actualizada; state "tras salir y guardar"
for _ in $(seq 10); do [ "$(version)" = 2.0 ] && [ -n "$(main_pid)" ] && break; sleep 2; done; sleep 22; front; sleep 2; shot 5b-actualizada; state "final"
say "marcas y firma después"; note sh -c "xattr -lr $APP | cut -d: -f2- | sort | uniq -c"; note codesign --verify --deep --strict -vv $APP; note spctl -a -vv $APP
[ -n "$(main_pid)" ] || say "no se ha vuelto a abrir sola"
finish; open $APP & sleep 25; shot 6-segunda-vez; state "abierta otra vez a mano"
note sh -c "log show --last 6m --predicate 'process == \"Autoupdate\" OR process == \"syspolicyd\" AND eventMessage CONTAINS \"Nota\"' --style compact | tail -60"
finish

say "7. Abierta sin arrastrarla a Aplicaciones"
rm -rf $APP; ditto $W/1/Nota.app $APP; xattr -w -r com.apple.quarantine "00c1;$(printf %x $(date +%s));Safari;" $APP
defaults write $ID SULastCheckTime -date "$(date -u '+%Y-%m-%d %H:%M:%S +0000')"
open $APP & sleep 25; P=$(pgrep -f Nota.app/Contents/MacOS | tail -1); note /tmp/drive "front $P"; key "32 cmd" 5; shot 7a-sin-mover; key 36 6; shot 7b-sin-mover; key 36 8; shot 7c-sin-mover; state "sin mover"; finish
# El aviso se queda en pantalla y taparía la otra prueba.
[ "$KIND" = lanzador ] || exit 0
say "8. Primera descarga, sin aprobar"
rm -rf $APP; ditto $W/1/Nota.app $APP; xattr -w com.apple.quarantine "0081;$(printf %x $(date +%s));Safari;" $APP; note spctl -a -vv $APP
open $APP & sleep 8; shot 8-primera-descarga; killall CoreServicesUIAgent; finish; kill $(jobs -p) 2>/dev/null
rm -f $W/clave $W/k.der

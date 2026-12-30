# Capturas dibujando como lo ve el usuario, y Cmd+H.
OUT=${OUT:-$PWD/mac-out}; rm -rf "$OUT"; mkdir -p "$OUT"
export LANG=es_ES.UTF-8 LANGUAGE=es
swiftc -O .github/mac/drive.swift -o /tmp/drive || exit 1
cargo build -q --locked --example demo
L="$OUT/salida.txt"
do_it() { echo "== $1" >> "$L"; /tmp/drive "$1"; sleep 0.25; }
shot() { sleep 2; screencapture -x "$OUT/$1.png"; }
# La primera ventana tarda en pintarse en estas máquinas.
DIALOGO=atajos target/debug/examples/demo > "$OUT/demo.txt" 2>&1 & P=$!; sleep 25; /tmp/drive "front $P" >> "$L" 2>&1; shot demo; sleep 5; shot demo2; kill $P
target/debug/examples/keys >> "$L" 2>&1 & P=$!; sleep 20; /tmp/drive "front $P" >> "$L" 2>&1; shot lienzo
do_it "key 100"; shot zoom; do_it "key 53"; do_it "key 101"; shot deshacer; do_it "key 53"; do_it "key 97"; do_it "key 45 cmd"
do_it "key 4 cmd"; sleep 1.5
echo "visible: $(osascript -e "tell application \"System Events\" to get visible of (first process whose unix id is $P)" 2>&1)" >> "$L"; shot oculta
kill $P

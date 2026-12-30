# Prueba con pulsaciones de verdad. Deja lo que imprime la app y las capturas en $OUT.
OUT=${OUT:-$PWD/mac-out}; rm -rf "$OUT"; mkdir -p "$OUT"
export LANG=es_ES.UTF-8 LANGUAGE=es
swiftc -O .github/mac/drive.swift -o /tmp/drive
L="$OUT/salida.txt"
target/debug/examples/keys >> "$L" 2>&1 & P=$!; sleep 6
osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $P) to true"; sleep 1
do_it() { echo "== $1" >> "$L"; /tmp/drive "$1"; sleep 0.25; }
shot() { sleep 1; screencapture -x "$OUT/$1.png"; }
for k in "44 cmd shift"; do do_it "key $k"; done; shot atajos; do_it "key 53"; sleep 0.5
do_it "key 100"; shot zoom; do_it "key 53"; do_it "key 101"; shot deshacer; do_it "key 53"; do_it "key 97"
for k in "8 cmd" "18 cmd" "19 cmd" "116 ctrl" "121 ctrl" "97" "49 ctrl" "123 cmd" "124 alt" "126 cmd" "51 alt" "19 alt" "8 ctrl" "8" "2 cmd" "36 cmd" "41 cmd" "46 cmd"; do do_it "key $k"; done
do_it "key 98"
for k in "0 cmd" "8 cmd" "124 cmd" "9 cmd" "51 alt" "6 cmd" "6 cmd shift" "123 cmd" "7"; do do_it "key $k"; done
read x y w h < <(osascript -e "tell application \"System Events\" to get {position, size} of window 1 of (first process whose unix id is $P)" | tr -d ','); cx=$((x+w/2)); cy=$((y+h*3/4)); echo "ventana $x $y $w $h" >> "$L"
for a in "click $cx $cy" "click $cx $cy cmd" "click $cx $cy ctrl" "wheel $cx $cy 3" "wheel $cx $cy 3 cmd"; do do_it "$a"; sleep 0.3; done
do_it "key 4 cmd shift"; do_it "key 4 cmd"; sleep 1
echo "visible: $(osascript -e "tell application \"System Events\" to get visible of (first process whose unix id is $P)")" >> "$L"
kill $P

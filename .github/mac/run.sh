# Prueba con pulsaciones de verdad. Deja lo que imprime la app y las capturas en $OUT.
OUT=${OUT:-$PWD/mac-out}; mkdir -p "$OUT"
export LANG=es_ES.UTF-8 LANGUAGE=es
swiftc -O .github/mac/drive.swift -o /tmp/drive
app=target/debug/examples/keys
open_app() { env "$@" $app > "$OUT/$name.txt" 2>&1 & P=$!; sleep 5; osascript -e "tell application \"System Events\" to set frontmost of (first process whose unix id is $P) to true" || true; sleep 1; }
close_app() { screencapture -x "$OUT/$name.png"; kill $P; wait $P 2>/dev/null; sleep 1; }
name=lienzo; open_app A=1
for k in "45 cmd" "1 cmd" "1 cmd shift" "13 cmd" "3 cmd" "4 cmd shift" "6 cmd" "6 cmd shift" "46 ctrl" "24 cmd shift" "29 cmd" "3 cmd ctrl" "96" \
  "8 cmd" "7 cmd" "9 cmd" "0 cmd" "18 cmd" "19 cmd" "49 ctrl" "116 ctrl" "121 ctrl" "123 cmd" "124 alt" "126 cmd" "51 alt" "19 alt" "8 ctrl" "8" "2 cmd" "36 cmd" "41 cmd"; do echo "== $k" >> "$OUT/lienzo.txt"; /tmp/drive "key $k"; sleep 0.2; done
echo "== control: Cmd+H y Cmd+M" >> "$OUT/lienzo.txt"
close_app
name=raton; open_app A=1
osascript -e "tell application \"System Events\" to get {position, size} of window 1 of (first process whose unix id is $P)" >> "$OUT/raton.txt" 2>&1
read x y w h < <(osascript -e "tell application \"System Events\" to get {position, size} of window 1 of (first process whose unix id is $P)" | tr -d ','); cx=$((x+w/2)); cy=$((y+h*3/4))
for a in "click $cx $cy" "click $cx $cy cmd" "click $cx $cy ctrl" "wheel $cx $cy 3" "wheel $cx $cy 3 cmd"; do echo "== $a" >> "$OUT/raton.txt"; /tmp/drive "$a"; sleep 0.3; done
close_app
name=campo; open_app CAMPO=1
for k in "0 cmd" "8 cmd" "124 cmd" "9 cmd" "51 alt" "6 cmd" "123 cmd" "7"; do echo "== $k" >> "$OUT/campo.txt"; /tmp/drive "key $k"; sleep 0.3; done
close_app
for w in atajos zoom deshacer; do name=$w; open_app ABRE=$w; close_app; done
name=ocultar; open_app A=1; /tmp/drive "key 4 cmd"; sleep 1; osascript -e "tell application \"System Events\" to get visible of (first process whose unix id is $P)" >> "$OUT/ocultar.txt" 2>&1; close_app
cat "$OUT"/*.txt

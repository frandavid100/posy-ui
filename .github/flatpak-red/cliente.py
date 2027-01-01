"""Una app sin permiso de red. Cada argumento es una manera de llegar al servidor del equipo."""
import os, socket, subprocess, sys
import gi
from gi.repository import Gio, GLib
AYUDANTE = "io.github.frandavid100.PosyPrueba"
def directo():
    with socket.create_connection(("127.0.0.1", 8123), 3) as s:
        s.sendall(b"GET / HTTP/1.0\r\n\r\n")
        return s.recv(64)
def ayudante():
    """Pasa un extremo de un socket por D-Bus: por el otro llega la respuesta poco a poco."""
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    ours, theirs = socket.socketpair()
    fds = Gio.UnixFDList.new(); n = fds.append(theirs.fileno()); theirs.close()
    bus.call_with_unix_fd_list_sync(AYUDANTE, "/", AYUDANTE, "Talk", GLib.Variant("(h)", (n,)), None, 0, 20000, fds, None)
    del fds  # Si no, este lado también lo tiene abierto y la respuesta no acaba nunca.
    ours.settimeout(10)
    out = b""
    while more := ours.recv(64): out += more
    return out
def subsandbox():
    return subprocess.run(["flatpak-spawn", "--share=network", "python3", "/app/bin/cliente.py", "directo"], capture_output=True, text=True, timeout=20)
def info():
    return [l.strip() for l in open("/.flatpak-info") if l.startswith("shared=")]
for what in sys.argv[1:]:
    try: print("RESULTADO", what, "->", globals()[what]())
    except Exception as e: print("RESULTADO", what, "-> FALLA", type(e).__name__, str(e)[:160])

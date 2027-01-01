"""Un programa aparte, con permiso de red, que se abre solo cuando alguien lo llama y se cierra después."""
import socket
from gi.repository import Gio, GLib
NAME = "io.github.frandavid100.PosyPrueba"
XML = f"<node><interface name='{NAME}'><method name='Talk'><arg type='h' direction='in'/></method></interface></node>"
loop = GLib.MainLoop()
def call(bus, sender, path, iface, method, args, inv):
    fd = inv.get_message().get_unix_fd_list().get(args[0])
    out = socket.socket(fileno=fd)
    try:
        with socket.create_connection(("127.0.0.1", 8123), 3) as s:
            s.sendall(b"GET / HTTP/1.0\r\n\r\n")
            out.sendall(s.recv(64))
    except Exception as e: out.sendall(repr(e).encode())
    out.close(); inv.return_value(None); GLib.timeout_add(500, loop.quit)
Gio.bus_own_name(Gio.BusType.SESSION, NAME, 0, lambda bus, n: bus.register_object("/", Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0], call), None, None)
loop.run()

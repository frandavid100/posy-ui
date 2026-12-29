# posy-ui

Piezas de interfaz comunes a Leaf, Stem y Petal, en GTK 4 y libadwaita. El diseño de referencia es
el de Leaf. El nombre es provisional.

Cada app fija una versión concreta, igual que hace con su motor:

```toml
posy-ui = { git = "https://github.com/frandavid100/posy-ui", rev = "…" }
```

## Menú de elemento

Un solo menú por elemento, para cambiarlo y para insertarlo: título arriba, ajustes en submenús de un
solo nivel y las opciones de insertar siempre abajo.

```rust
let menu = ElementMenu::new("Tabla");
let rows = menu.submenu("Filas y columnas");
rows.switch("Fila de encabezado", "win.table-header");
rows.command("Eliminar fila", "win.row-delete");
menu.home().command("Combinar celdas", "win.cells-merge");
menu.insert().command("Insertar tabla", "win.table-insert");
bar.append(&menu.button("stem-table-symbolic"));
```

- La app activa y desactiva sus acciones; la pieza pone en gris las filas, y también un submenú
  cuando no queda nada utilizable dentro.
- `callback` hace una orden sin acción y `widget` mete cualquier otro control, como una paleta.
- Los textos los pone la app, ya traducidos.
- Escape sale primero del submenú y después del menú.

## Probar

Hacen falta `libgtk-4-dev` 4.14 y `libadwaita-1-dev` 1.5.

- `cargo run --example menus`: los menús de Stem y Petal, sin sus documentos.
- `xvfb-run cargo test`

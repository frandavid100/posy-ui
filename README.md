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
- Un submenú se puede llenar en el `connect_show` del menú. Si cambia con el menú abierto, `refresh`.
- Escape sale primero del submenú y después del menú.

## Barra inferior

Cada herramienta está siempre en la barra, en la barra si hay sitio, o solo en «Más opciones» (⋮).

```rust
let bar = Toolbar::new(
    vec![
        Group::new("Texto", vec![Tool::toggle("bold", "format-text-bold-symbolic", "Negrita", "win.bold").placed(Placement::Always)]),
        Group::new("Elementos", vec![
            Tool::menu("table", "stem-table-symbolic", &table_menu).of("table"),
            Tool::new("table-style", "stem-table-style-symbolic", "Estilo de tabla", &style).only_of("table"),
            Tool::button("note", "stem-note-symbolic", "Nota…", "win.note").placed(Placement::More),
        ]),
    ],
    None,
);
view.add_bottom_bar(&bar.root);
bar.follow(Some("table")); // al cambiar la selección
```

- `of` pone la herramienta delante cuando se selecciona su elemento; `only_of` la enseña solo entonces.
- El segundo argumento de `Toolbar::new` va a la derecha, como el resumen de la selección de Stem.
- `set_placement` cambia el sitio de una herramienta. Falta la ventana para que lo elija el usuario.
- `connect_more_closed` avisa al cerrarse «Más opciones», para devolver el foco al documento.
- La app guarda el `Toolbar` mientras exista la ventana.
- Las herramientas en «Más opciones» necesitan icono y nombre.

## Paleta de colores

Los diez colores del tema con sus tonos, una opción sin color y «Otro color…».

```rust
let palette = Palette::new("Sin relleno", |color| match color {
    Color::None => …,
    Color::Theme { index, tint } => …, // ligado al tema del documento
    Color::Custom(rgba) => …,
});
menu.submenu("Color de celda").widget(&palette.root);
palette.set_theme(&colors); // al abrir un documento o cambiar su tema
```

- Orden de los colores: fondo 1, texto 1, fondo 2, texto 2 y los seis énfasis.
- En GridCraft, `index` y `tint` se pasan tal cual: `{"theme": index, "tint": tint}`.
- En DeckCraft son `{"scheme": nombre, "lumMod": (1 - |tint|) × 100000}` y, si `tint` es positivo,
  además `"lumOff": tint × 100000`.

## Probar

Hacen falta `libgtk-4-dev` 4.14 y `libadwaita-1-dev` 1.5.

- `cargo run --example demo`: la barra y los menús de Stem, sin sus documentos; con `APP=petal`, los de Petal.
- `xvfb-run cargo test`

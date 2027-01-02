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
- Lo que cambia cada vez que se abre, como llenar un submenú, va en `menu.connect_opening`. Si cambia con el menú abierto, `refresh`.
- Escape sale primero del submenú y después del menú.
- En la barra, mejor sin crear nada hasta que se abre: `LazyMenu::new("Tabla", |menu| …)` con
  `Tool::lazy_menu`, y `menu::set_lazy_menu_model` en vez de `set_menu_model`. En Stem ahorra un 15 %
  del arranque. Lo que la app guarde de `fill` no existe hasta entonces, y debe ir con `weak`.
  Dentro de `fill`, `connect_opening` y no `connect_show`, que la primera vez ya ha pasado.

## Accesibilidad

`access` reúne lo que hace falta para usar la app con un lector de pantalla o sin ratón.

```rust
// F6 y Mayús+F6 pasan de una zona a otra. En el documento, Tab ya sirve para otra cosa.
access::cycle_zones(&window, move || vec![documento(), panel.root.clone().upcast(), bar.root.clone(), header.clone().upcast()]);
// Libadwaita lee el botón de un `AdwSplitButton` con el nombre de su flecha.
access::name_split(&present, "Presentar", "Opciones para presentar");
// Las filas con un número (`AdwSpinRow`), que libadwaita le esconde al lector. Una vez, al arrancar.
access::show_spin_rows();
// Algo que cambia lejos del foco.
access::announce(&entry, "3 resultados");
// Un lienzo que dice dónde se está (guardar `SpokenName` en el propio lienzo)
self.spoken.set(self, "A10, 2.100 €");
```

- F6 no hace nada dentro de un menú o de un diálogo, y se salta las zonas ocultas.
- Con Tab se entra en una lista del panel y se sale de ella; por dentro se va con las flechas.
  `one_stop` hace lo mismo en una lista de la app. Necesita GTK 4.18.
- Una herramienta que enseña un valor («Formato de número», con «Moneda») también lo dice.

### En Windows y en Mac

El GTK de MSYS2 y el de Homebrew vienen sin AccessKit, y sin él el lector de pantalla no ve nada de
la ventana. `packaging/gtk-accesskit.sh` vuelve a compilar esa biblioteca, en la misma versión y con
las mismas opciones, y la pone en su sitio. Va después de instalar las dependencias y antes de
empaquetar; la app no cambia.

Lleva además un añadido para que se lea el texto de un lienzo que implemente `GtkAccessibleText`, y
para que se digan los avisos de `access::announce`. Sin él, GTK 4.24 no hace ninguna de las dos
cosas en estos sistemas, y además puede cerrar la app con un lector encendido. Si deja de encajar
con una GTK nueva, todo lo demás sigue igual y sale un aviso en el resumen de la ejecución: hay que
rehacerlo, o quitarlo si GTK ya lo trae.

```yaml
- uses: actions/cache@v4
  with:
    path: gtk-accesskit
    key: gtk-accesskit-${{ runner.os }}-${{ hashFiles('packaging/gtk-accesskit.sh') }}
- run: bash packaging/gtk-accesskit.sh gtk-accesskit   # en Windows, con `shell: msys2 {0}`
```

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
- `hidden_first` pasa una herramienta a ⋮ antes que las demás cuando falta sitio, sin cambiar el orden.
- El segundo argumento de `Toolbar::new` va a la derecha, como el resumen de la selección de Stem.
- `set_customizable` añade a ⋮ «Personalizar la barra…», donde se eligen el sitio y el orden:

  ```rust
  bar.set_customizable(&settings.string("toolbar"), |now| settings.set_string("toolbar", now));
  ```

  La app solo guarda el texto. El cambio se ve en todas sus ventanas a la vez, y las herramientas que
  salen con su elemento (`only_of`) no se colocan. `customize` abre la ventana desde otro sitio.
- `set_placement` cambia el sitio de una herramienta desde la app, sin guardarlo.
- `bar.open("table")` abre una herramienta por su nombre, esté en la barra o en «Más opciones», para un
  atajo de teclado. Devuelve `false` si está en gris o es de un elemento sin seleccionar.
- `connect_more_closed` avisa al cerrarse «Más opciones», para devolver el foco al documento.
- La app guarda el `Toolbar` mientras exista la ventana.
- Las herramientas en «Más opciones» necesitan icono y nombre.

## Paleta de colores

El selector estándar de GTK, el mismo que usa Leaf, y debajo los diez colores del tema del documento.

```rust
let palette = Palette::new("Sin relleno", |color| match color {
    Color::None => …,
    Color::Theme(index) => …, // ligado al tema del documento
    Color::Fixed(rgba) => …,
});
menu.submenu("Color de celda").widget(&palette.root);
palette.set_theme(&colors); // al abrir un documento o cambiar su tema
palette.set_current(Some(Color::Fixed(rgba))); // al cambiar la selección o abrir el menú
```

- `set_current` marca el color de la selección: uno estándar, uno del tema o la opción sin color. Uno
  fijo no se marca en el tema aunque coincida. Si no se llama, no se marca ninguno.
- Sin opción sin color, `Palette::new(None, …)`.
- Se rellena al abrir su menú por primera vez, así que crearla no cuesta nada. `set_theme` y
  `set_current` se pueden llamar antes.
- Orden de los colores del tema: fondo 1, texto 1, fondo 2, texto 2 y los seis énfasis.
- En GridCraft, el índice se pasa tal cual en `theme`; en DeckCraft es el nombre: `bg1`, `tx1`,
  `bg2`, `tx2`, `accent1`…

## Deshacer y rehacer

Dos botones en la cabecera, cada uno con la lista de sus pasos.

```rust
let history = History::new(
    "win.undo", // o "win.undo(1)" si la acción lleva el número de pasos
    "win.redo",
    move |redo| steps(redo), // nombres ya traducidos, el más reciente primero
    move |redo, count| { …; canvas.grab_focus(); },
);
header.pack_start(&history.root);
document_menu.append_section(None, &history.menu);
history.set_room_at(&narrow, Room::Buttons); // sin las listas
history.set_room_at(&narrowest, Room::Menu); // en el menú del documento
```

- La app desactiva `win.undo` y `win.redo` cuando no hay pasos; las listas se ponen en gris con ellos.
- Los pasos se piden al abrir la lista, y se enseñan hasta 20 filas.
- Un `None` se junta con el paso que le sigue: así, lo escrito letra a letra sale en una sola fila.

Cuando no queda nada que rehacer, el mismo botón puede repetir lo último, como en Leaf:

```rust
history.set_repeat("win.repeat", move || names(), move |count| repeat(count)); // la más reciente primero
history.show_repeat(!can_redo && can_repeat); // después de cada cambio
```

- Solo la app sabe qué se puede repetir: guarda las órdenes de formato, no lo escrito.
- El atajo, F4, lo pone la app.

## Zoom

Un solo desplegable, a todo el ancho del menú del documento: los dos pasos, los ajustes de la app y
los tantos por ciento.

```rust
let zoom = Zoom::new("win.zoom-out", "win.zoom-in", &[("Ajustar a la ventana", "win.zoom(0)")], |percent| format!("win.zoom({percent})"));
first_section.append_item(&Zoom::item());
let popover = gtk::PopoverMenu::from_model(Some(&menu));
zoom.attach(&popover);
zoom.set(88.0); // cuando cambia
```

- Las acciones se escriben con su valor: con uno decimal, `win.zoom(100.0)`.
- Aumentar y disminuir no cierran la lista; elegir una opción cierra la lista, pero no el menú.
- La app desactiva `zoom-out` y `zoom-in` al llegar a sus límites.

## Diálogos de cerrar, guardar, contraseña y pérdidas

Funciones que esperan la respuesta, para usarlas dentro de `glib::spawn_future_local`. El primer
argumento es la ventana.

```rust
match dialogs::ask_save(&window, "gastos.xlsx").await {
    Changes::Cancel => return,
    Changes::Discard => {}
    Changes::Save => save().await,
}
```

- `ask_save_all`, al cerrar una ventana con varios archivos cambiados: devuelve cuáles guardar.
- `save_failed` ofrece guardar en otro sitio; `open_failed` solo avisa.
- `ask_losses` avisa de lo que se perdería. La app dice por qué y, si lo sabe, qué partes; sin
  ellas, el título dice que «podría perderse» algo, no que se pierde.
  Si nunca sobrescribe el original, como Petal, no se ofrece «Guardar de todos modos».
- `ask_password` pide la contraseña al abrir. Se repite con `wrong` mientras no sea la buena:

  ```rust
  let mut password = None;
  let mut wrong = false;
  loop {
      match open(&path, password.as_deref()) {
          Err(Error::Password) => {
              password = Some(match dialogs::ask_password(&window, &name, wrong).await {
                  Some(password) => password,
                  None => return,
              });
              wrong = true;
          }
          other => break other,
      }
  }
  ```

- `ask_protection` la pone, la cambia o la quita. La app añade una frase si le hace falta, como la de
  Leaf sobre las copias de recuperación, y avisa de que hay que guardar para que valga.
- Al descartar los cambios, la app borra también su copia de recuperación, si la tiene.
- Al guardar bien no se avisa.
- `scrolled_list(&list, 240)` pone una lista larga en un marco con las cuatro esquinas redondas, que no se
  desplaza con ella. La lista va sin `boxed-list`.

### Aviso en la cabecera

```rust
let losses = LossesButton::new("win.save-as");
header.pack_end(&losses.root);
losses.show(t!("Saving this workbook leaves these parts out:"), &parts); // al abrirlo
losses.hide(); // al guardar o cambiar de documento
```

- Está escondido mientras no hay nada que avisar. Es para partes concretas del documento abierto, no
  para una pérdida que solo es posible.
- Leaf enseña ahí también lo que otras apps no verán de un ODT. Eso no está en la biblioteca.

### Si otro programa cambia el archivo abierto

`FileWatch` pone un aviso con «Recargar» y pregunta antes de pisar el cambio al guardar. Hay una por documento.

```rust
let watch = FileWatch::new(dirty, reload, save_copy); // ¿hay cambios sin guardar?, volver a abrirlo, guardar una copia
view.add_top_bar(&watch.root);

// Al abrir: cómo está, justo antes de leerlo.
let stamp = Stamp::of(&path);
let document = open(&path)?;
watch.follow(Some((&path, stamp)));

// Al guardar en su sitio.
match watch.before_saving(&window, &path).await {
    Losses::Cancel => return,
    Losses::Copy => return save_copy().await,
    Losses::Overwrite => {}
}
let saving = watch.saving(); // solo hace falta si se escribe en otro hilo
write(&path).await?;
watch.follow(Some((&path, Stamp::of(&path))));
drop(saving);
```

- El guardado automático no pregunta: si `watch.changed()`, no escribe. Con `set_autosave(true)` el aviso dice
  que está en pausa. Vuelve solo cuando se recarga, se sobrescribe o se guarda una copia.
- Con cambios sin guardar, «Recargar» pregunta antes. `reload` solo se llama cuando ya se pueden descartar. Tiene que
  leer el archivo entero antes de soltar el documento abierto: si falla, se queda el que había y se avisa con `open_failed`.
- Al guardar una copia, el documento pasa a ser la copia, y se llama a `follow` con ella.
- Al volver a abrir un archivo que ya está abierto, la app enseña su pestaña; si ha cambiado, `changed()` pone el aviso.
- Compara tamaño y fecha, y mira al recibir el aviso del sistema, al volver a la ventana y al guardar. En Flatpak y en
  carpetas de red puede no llegar el aviso del sistema: entonces sale al volver a la ventana.
- Si el archivo se ha movido o borrado, al guardar a mano se crea otra vez. El guardado automático no lo crea: con
  `set_autosave(true)`, `changed()` devuelve `true` y, si hay cambios sin guardar, el aviso lo dice y ofrece guardar una
  copia. La app guarda mientras tanto la copia de recuperación.

## Nombres de sección en el panel

Encima de las miniaturas de cada sección, en Leaf y Petal. Empieza donde la miniatura y no pasa de su otro
borde: si no cabe, se corta y se lee entero en su rótulo. Al pulsarlo abre su menú.

```rust
let name = posy_ui::SectionName::new("Resultados", "Sección: Resultados", width, move |_| menu(i));
list.append(&name.root);
```

- `width` es el ancho de la miniatura. Si cambia, `set_width`.
- Con las miniaturas centradas, `root` se añade tal cual. Si van detrás de un número, delante de `root` va un
  hueco tan ancho como ese número, sin separación: el botón ya sobresale `section::PADDING` píxeles.
- El menú se pide cada vez que se abre.

## Pestañas de documentos

libadwaita, de la 1.5 a la 1.10 al menos, puede cerrar la app al arrastrar pestañas: si a la vez se abre
o se cierra otra, o si una se saca de un tirón cuando ya quedan menos. `tabs` lo evita sin cambiar nada a
la vista.

```rust
use posy_ui::tabs;

tabs::watch(&bar); // una vez por cada AdwTabBar, al crearla
view.connect_close_page(|view, page| {
    tabs::close(view, page, true); // en lugar de view.close_page_finish(page, true)
    glib::Propagation::Stop
});
tabs::change_view(&bar, &other_view); // en lugar de bar.set_view, si ya tenía otra
```

- `close` dice si se ha cerrado. Devuelve `false` si, mientras se preguntaba por los cambios, la pestaña se
  fue a otra ventana.
- Tras abrir o cerrar una, no se puede arrastrar durante 0,6 s. Los clics funcionan siempre.
- Con `view.is_transferring_page()`, la app no debe cerrar ni abrir pestañas: hay una en el aire.
- La vista emite `page-reordered` sin que nada se mueva, para que la barra olvide el último lugar.

## Símbolos y emoji

`symbols::show(&window, &recent, |symbol| …)` enseña los símbolos que no están en el teclado, por
grupos, y los emoji de GTK. Es el diálogo de Leaf. Los últimos usados los guarda la app, con
`symbols::remember`, y salen los primeros.

## Iconos

Un icono por concepto. Van dentro de la biblioteca: la app no tiene que instalarlos.

```rust
use posy_ui::icons;
Tool::menu("table", icons::TABLE, &table_menu)
```

- Las piezas los cargan solas. Si la app usa uno antes de crear ninguna, `icons::install()`.
- Los iconos de un concepto que solo tiene una app se quedan en ella.
- Para compilar hace falta `glib-compile-resources`, que en Ubuntu viene con `libgtk-4-dev`.
- El origen de cada uno está en `data/icons/SOURCES.md`.

## Panel lateral

El de Leaf: Inicio en una pestaña sin tocar, y abajo, fijas, Navegación y Revisión.

```rust
let sidebar = Sidebar::new("Hojas"); // el nombre de las miniaturas
sidebar.header.pack_start(&search_button);
sidebar.header.pack_end(&main_menu);
sidebar.set_pages(&thumbnails);
sidebar.set_pages_name("Diseños"); // si cambian de nombre un rato; después, el de antes
sidebar.set_add(&new_sheet_button);
sidebar.set_search(&search);
sidebar.connect_view(move |view| search_button.set_active(view == View::Search));
split.set_sidebar(Some(&sidebar.root)); // de 240 px, como en Leaf
```

- El panel desplaza las miniaturas: la app le da la lista, sin `ScrolledWindow`.
- Si los botones de la ventana van a la izquierda, como en Mac, el panel no enseña su título: no cabe
  con ellos.
- La app guarda el `Sidebar` mientras exista la ventana o la pestaña.

### Inicio

```rust
sidebar.start.set(start::Kind::Recovery, cards); // y start::Kind::Template
sidebar.start.set_preview(start::Kind::Recovery, &id, &paintable); // cuando esté dibujada
sidebar.start.connect_choice(|choice| match choice { … });
sidebar.set_starting(true); // al abrir una pestaña; false al empezar a escribir
```

- La app guarda las copias, las lista y las abre. Si hay alguna, conviene abrir el panel aunque
  estuviera escondido. Al recuperar o descartar una, hay que quitarla de las demás pestañas.
- Si una copia tiene contraseña, `set_locked` pone un candado en vez de la miniatura.
- `Choice::Discard` llega ya confirmado.
- El historial son los archivos que la app apunta en `gtk::RecentManager` con su nombre, los mismos del menú
  «Abrir reciente». `start.show_recent("Stem")` lo llena; se llama al enseñar el panel y cuando avise
  `RecentManager`. Al pulsar llega `Choice::Open` con la dirección. Sale el último, después de las plantillas.
- Sus miniaturas las guarda la app, después de apuntar el archivo al abrirlo o guardarlo, con
  `thumbnails::keep("Stem", &uri, Some(&imagen))`. Con contraseña, `None`: borra la que hubiera y sale un candado. Sin
  miniatura sale el icono del tipo de archivo. El panel no abre ningún documento. Después de «Borrar recientes»
  hay que llamar a `thumbnails::clean`.
- En Flatpak, un archivo abierto desde Archivos deja el historial al cerrar la sesión, porque pierde el permiso. Los
  elegidos en el diálogo de abrir o de guardar se quedan.
- `start::templates_folder` y `start::templates` buscan las plantillas del sistema. Una plantilla se
  abre como documento nuevo, sin su ruta, para no escribir encima.

### Estructura

`outline.set_kinds` pone el filtro, `outline.set` las filas con su nivel, y `connect_activated` dice a
cuál hay que ir. `outline.select` marca dónde está el usuario.

```rust
outline.connect_menu(|id| is_name(id), move |id, x, y| open_menu(id, x, y)); // qué filas tienen menú, y abrirlo
```

Esas filas llevan ⋮ a la derecha. El menú se abre también con el botón derecho, la pulsación larga y la tecla Menú.
Tiene que colgar de `outline.root`, no de la fila, que puede desaparecer con él abierto. Al cerrarlo, el foco
vuelve a donde estaba.

### Revisión

`review.set_kinds` y `review.set`, con una tarjeta (`Finding`) por comentario, error o corrección.
`connect_act` dice qué se ha pulsado: ir al sitio, uno de sus botones o una respuesta.

- Un comentario se abre a todo el panel, con las respuestas en burbujas y un campo para responder: los que
  llevan `can_reply` o respuestas, y las notas, con `opens: true`. Al abrirlo llega también `Act::Go`.
  `own` dice que lo ha escrito quien usa la app, y va en color. De `more`, las claves `resolve` y
  `reopen` son el botón ✓ de arriba, y las demás van en su menú ⋮.
- Con un comentario o una conversación abierta solo hay una barra: volver, el texto citado y sus botones. El
  panel esconde la suya, `sidebar.header`, y la vuelve a poner al salir o al cambiar de vista.
- Comentar y preguntar se empiezan igual. `set_can_comment(true)` y, con un servicio elegido,
  `set_can_ask(true)` ponen los botones al pie de la lista. Al pulsarlos llegan `Act::Comment` y `Act::Ask`, y la app
  contesta con `compose(título, sitio, "")` o `ask(…)`: lo mismo que desde su menú o su atajo. Sin nada
  elegido, el título dice a qué se refiere: el párrafo, la celda o la diapositiva del cursor, o el documento entero
  en una pregunta. Lo escrito llega en `Act::New` o `Act::Question`. La app lo añade, llama a `set` y abre el
  comentario con `reveal` o la conversación con `show_page`. Si falla, vuelve a llamar con lo escrito.
- Las tarjetas del asistente llevan `page: true` y al pulsarlas llega `Act::Open`.
- Para abrirlo desde su marca en el documento, `sidebar.reveal(&id)`. `set_filter`, `show_kind` y empezar
  una comparación vuelven a la lista.
- Lo que se está escribiendo no se pierde cuando cambia la lista.
- Se puede llamar a `set` en cada cambio aunque haya cientos: solo se rehace lo que cambia, y una lista
  larga se llena poco a poco. Para eso el `id` tiene que ser el mismo mientras lo sea el hallazgo, sin
  depender de su número en la lista. Lo mismo vale en Estructura. `examples/speed.rs` lo mide.
- `sidebar.reveal(&id)` va a la tarjeta de un hallazgo y le da el foco, para cuando se pulsa su marca
  en el documento. Si el panel está cerrado, la app lo abre antes.
- Con `set_can_compare(true)` sale el botón de comparar. Al empezar, la app llama a `set_comparison`
  con el nombre de la otra versión y añade las diferencias como hallazgos. En algo añadido, el botón
  debe decir «Quitar», no «Recuperar». `set_comparison_note` pone un aviso sobre cómo se compara.
  También sirve para decir que la lista no está completa o qué no se compara.
- Si algo no se puede hacer, el motivo va en `Finding::problem` y la tarjeta se queda en la lista.
- `set_all` pone los botones de recuperar o conservar todas las diferencias, que llegan como `Act::All`.
  Cuando no quede ninguna, hay que quitarlos con una lista vacía.

### Búsqueda

```rust
let search = Search::new(t!("Search the Workbook"), t!("Entire Cells"), &[t!("Workbook"), t!("Sheet")]);
search.connect_find(|query| …); // busca con el motor y llama a search.set(hits)
search.connect_act(|act| match act { … }); // ir, reemplazar uno o todos, y cerrar con Escape
sidebar.set_search(&search.root);
```

- Ctrl+F y Ctrl+H: `sidebar.show(View::Search)` y después `search.start(replace)`.
- `search.refresh()` va en cada cambio del documento, también después de reemplazar: solo busca si se
  está viendo. Tras reemplazar uno, la pieza elige el siguiente y manda `Act::Go`.
- `Hit::group` reúne los resultados bajo un título, como los de cada hoja. En Petal va vacío.
- `search::first` busca el texto dentro de una celda, para resaltarlo.
- «Reemplazar todo» solo debe tocar lo que está en la lista. Con GridCraft no sirve pasar la orden a
  `edit.replace`: `edit.find` mira el texto con formato («1.290,00 €») y `edit.replace`, el valor
  guardado («1290»), también con `lookIn: formulas`. Cambiaría celdas que no se han listado. Hay que
  buscar en el texto que se edita y escribir solo en las celdas de la lista, en un paso que se deshaga.

### Asistente

Una conversación, que solo está si se ha configurado un servicio. Va dentro de Revisión: cada
conversación es una tarjeta de la lista, que se abre a todo el panel, y se empieza con «Preguntar».

```rust
// Con `review::Act::Question(said)`: crear esto, ponerlo con `review.show_page` y `talk.ask(&said)`.
let chat = Assistant::new(&[]);       // sin nada que elegir arriba: lo decide la selección al preguntar
chat.set_notice(&t!("What you send goes to {service}."));
chat.connect_act(|act| match act {
    Act::Send(said, scope) => …, // chat.say(&said), chat.start() y posy_ai::start
    Act::Accept(id) => …,        // aplicarlo en un paso que se deshaga, y chat.decide(&id, …)
    …
});
```

- Sin servicio elegido, Revisión es la de siempre: sin «Preguntar» ni nada sobre la IA.
- La pieza no se conecta. Lo que llega se le da con `append`, y acaba con `finish` o con `fail`.
- `propose` enseña un cambio con Aceptar y Rechazar. No toca el documento: eso lo hace la app.
- Entiende el Markdown habitual de las respuestas. No carga imágenes ni pone enlaces: el texto de un
  documento podría usarlos para sacar datos fuera.
- Con la función `ai` de Cargo, `Conversation::new(&chat, account, document)` lo une todo: guarda lo dicho,
  envía, para, explica los errores y devuelve al modelo lo que se ha aceptado o descartado. La app solo
  escribe `Document`: qué se lee, qué cambios puede pedir el modelo y cómo se enseñan y se aplican.
  Al cambiar de servicio se empieza de nuevo, para no mandar a uno lo que se dijo a otro.
- «Asistente de IA…», en el menú principal, abre `assistant_settings::show(&window, APP_ID, "Stem", account,
  |account| …)`. Cada cambio llega en el momento, y `None` es apagado: quitar el botón y las tarjetas. La app guarda
  `account.save()` y al arrancar la recupera con `assistant_settings::restore`, que trae la clave del llavero.
- Maqueta: `APP=stem ESCENA=cambio cargo run --example assistant`.

## Atajos de teclado

```rust
posy_ui::shortcuts::show(&window, &[
    (t!("File"), vec![(t!("Open…"), "<Control>o"), (t!("Save"), "<Control>s")]),
    (t!("Interface"), vec![(t!("Zoom In"), "<Control>plus")]),
]);
```

- Es la ventana de GNOME, con su buscador. A los nombres se les quitan los puntos suspensivos.
- Primero «Archivo», después los grupos propios de la app y al final «Interfaz».
- Se abre con Ctrl+?, que pone la app.

## Teclas de cada sistema

En Mac los atajos van con Cmd. La app los escribe siempre como en Linux y `keys` los pasa a los de Mac;
en Linux y en Windows no cambia nada.

```rust
keys::set_accels(&app, "win.save", &["<Control>s"]); // en vez de app.set_accels_for_action
item.set_attribute_value("accel", Some(&keys::accel("<Control>z").to_variant()));
button.set_tooltip_text(Some(&format!("{} ({})", t!("Bold"), keys::label("<Control>b"))));

// Un clic o la rueda.
let command = gesture.current_event_state().contains(keys::COMMAND);
// Una tecla: a partir de aquí Cmd llega como Ctrl, y lo demás sigue igual.
let state = keys::state(key, state);
```

- `shortcuts::show` y las demás piezas ya enseñan las teclas de cada sistema: se les pasan las de Linux.
- `keys::text(key, state)` sustituye a `keys::state` al editar un texto que dibuja la app: además, Opción
  con una flecha va por palabras o por párrafos y Cmd, al principio o al final. Los campos de GTK ya lo hacen solos.
- `keys::writes(state)` dice si una letra se escribe. En Mac, Opción sirve para escribir (la arroba, los
  corchetes), así que no hay que descartarla. Se le pasan los modificadores del evento, sin convertir.
- `keys::free_digits(&tabs)`, si la app usa Ctrl con un número: en Mac, `AdwTabView` se queda con Cmd+1.
- En Mac cambian de tecla Reemplazar (Mayús+Cmd+H, porque Cmd+H oculta la app) y Pantalla completa
  (Control+Cmd+F, porque F11 enseña el escritorio). Siguen con Control las pestañas, las hojas (Re Pág y
  Av Pág), Ctrl+Espacio y Ctrl+M, porque allí Cmd con esas teclas es del sistema.

## Reducir movimiento

`animates(&widget)` dice si hay que animar los movimientos propios de la app: no, si en el sistema están apagadas
las animaciones o se ha pedido «Reducir movimiento» (GNOME 50). Sustituye a `is_gtk_enable_animations` y a
`adw::is_animations_enabled`. Se llama en cada movimiento y no hace falta subir la versión de GTK: en las
anteriores a la 4.22, que no tienen esa opción, solo mira las animaciones.

## Acerca de

```rust
let about = About { name: "Petal", id: APP_ID, version, developer, comments: t!("…"), repository: Some(page), news: &[] };
about.show(&window);
```

- `dialog()` lo devuelve sin abrir, para añadir agradecimientos o licencias.
- De `repository` salen la web y la página para avisar de un problema. Sin él no aparecen.
- Lleva siempre la información para entender un fallo: versión, paquete y sistema, nada personal.

## Actualizar en Mac

En Linux y en Windows actualiza la tienda o el instalador. En Mac, la app lo hace desde dentro con
[Sparkle](https://sparkle-project.org), que va en su paquete y dibuja sus ventanas.

```rust
// En `startup`. Fuera de Mac, o sin Sparkle en el paquete, es `None`.
let updates = Updates::start();
if let Some(updates) = &updates {
    group.add(&updates.row()); // «Buscar actualizaciones automáticamente», en Preferencias
}
```

- `check()` busca en el momento, para «Buscar actualizaciones…» en el menú. Sin actualizador no se enseña.
- La app se cierra con `app.quit`, que tiene que preguntar por los cambios sin guardar.
- `Info.plist` lleva `SUFeedURL` y `SUPublicEDKey`, y un `CFBundleVersion` que crece en cada versión.
- `.github/mac/package.py` monta la app de ejemplo: qué parte de Sparkle hace falta y en qué orden se firma.

## Conexión del asistente: `posy-ai`

En `ai/`, sin interfaz ni GTK, para que sirva también a una app que no use esta biblioteca.

```rust
let account = Account::new(Service::Mistral).model("…").key(posy_ai::keys::load(APP_ID, Service::Mistral)?…);
let running = posy_ai::start(account, request, move |event| …); // desde otro hilo
```

- Anthropic, Google, Mistral, OpenAI, Ollama en el propio equipo, u otra dirección compatible con OpenAI.
- `running.cancel()`, o soltarlo, corta la conexión al momento y no llega nada más.
- La clave va al llavero del sistema (Secret Service, Llaveros o el Administrador de credenciales), nunca
  a los ajustes. Sin llavero no se guarda: se avisa. No sale en `Debug` ni se envía sin cifrar fuera del equipo.
- `Error` dice qué ha pasado (clave, saldo, sin conexión, texto demasiado largo…); la app pone el texto.
- Las respuestas del asistente se devuelven tal cual (`Message::Assistant`): llevan firmas que el
  servicio comprueba.
- En Flatpak hace falta `--share=network`, que se pide para todos. Se descartó un programa auxiliar aparte.
- Las pruebas usan un servidor simulado. `ai/tests/keyring.sh` prueba el llavero sin tocar el del usuario.

## Traducción

Los textos van en inglés en el código, y cada idioma en un archivo PO que se incluye en el programa.

```rust
pub static TEXTS: Catalog = Catalog::new(&[("es", include_str!("../po/es.po"))]);

macro_rules! t {
    ($text:literal) => { TEXTS.text($text) };
}
```

- El idioma es el primero de los del sistema que esté traducido, también en `LANGUAGE=ca:es`.
- `i18n::fill("Sort {name}", &[("name", "A")])` rellena los huecos.
- `TEXTS.untranslated("es", "src", "t")` da los textos sin traducir, para una prueba.
- No admite plurales ni contextos de gettext. Para otro idioma basta añadir su archivo a la lista.

## Probar

Hacen falta `libgtk-4-dev` 4.14 y `libadwaita-1-dev` 1.5.

- `cargo run --example demo`: la barra y los menús de Stem, sin sus documentos; con `APP=petal`, los de Petal.
- `cargo run --example panel`: el panel lateral; admite `APP=petal` y `VISTA=inicio`, `estructura`, `revision` o `comparar`.
- `xvfb-run cargo test`

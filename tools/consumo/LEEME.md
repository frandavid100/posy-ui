# Cada versión, más ligera y más rápida

Compara una versión sin publicar de Leaf, Stem o Petal con la mejor publicada hasta la fecha, con los mismos documentos y sin tarjeta gráfica. Mide la memoria al abrir trece documentos (once en Petal) y tres tiempos: abrir la app, abrir un archivo grande y escribir en él.

```sh
git clone --depth 1 https://github.com/frandavid100/posy-ui /tmp/posy-ui
python3 /tmp/posy-ui/tools/consumo/medir.py leaf --archivo RUTA/Leaf-VERSIÓN-flatpark-x86_64.tar.xz
```

Cambia `leaf` por `stem` o `petal`. `--archivo` admite también una carpeta con `bin` y `share`, compilada en modo release.

## La regla
- **Betas y correcciones:** intentan mejorar y no pueden empeorar más de lo que varía la propia medida. Ese límite, distinto para cada app y cada medida, está en `limites.json`.
- **Versiones grandes (0.2, 0.3…):** añade `--grande`. Además de lo anterior, tienen que gastar menos memoria y ser más rápidas que la versión grande anterior, y por más de lo que varía la medida.

## El resultado
- **Compara solo cifras de la misma ejecución.** Las de otro día o de otro equipo no valen: pueden variar varios puntos sin que haya cambiado la app.
- **Última línea:** «bien», o «NO PUBLICAR TODAVÍA» con los motivos. El programa termina con 0 o con 3. Si hay un motivo que valga la subida, se publica y se explica en las notas de la versión.
- **«Igual: dentro de la variación»:** no se puede decir que haya mejorado ni empeorado.
- **Si pasa del límite por poco:** repite con `--rondas 10`: con más rondas el azar pesa menos y el límite baja. Con 5 rondas y sin haber cambiado nada, cada medida puede pasar del límite una vez de cada cien.
- **Un solo documento que empeora:** no impide publicar, pero mira por qué. Algunos ocupan unas veces más y otras menos, y por eso su límite es más alto.
- **«En conjunto»:** junta los tres tiempos, cada uno con el mismo peso. 100 es la versión con la que se compara; menos es más rápido.
- **Capturas:** mira las de `/tmp/vigilar/capturas`. Si la app no enseña el documento o lo escrito, la medida no vale.

Otras opciones: `medir.py leaf --entre beta.1 beta.2` compara dos versiones publicadas.

**Duración:** unos 15 minutos por versión, así que media hora si se comparan dos. La primera vez, 3 minutos más.

Hace falta Linux x86_64 con Docker, git, curl y Python 3.9 o posterior, y permiso para usar Docker. No uses el equipo para otra cosa mientras mide. La primera vez crea un contenedor con Ubuntu 26.10 y baja [los documentos](https://github.com/frandavid100/posy-ui/raw/1f702ad8613765a504b98166dabb7f0e8c85d703/tools/consumo/documentos-consumo-2.zip) (52 MB; su origen y sus licencias, en `SOURCES-*.md`, dentro). Las apps se abren dentro del contenedor, sin red y con un perfil vacío.

## Qué mide
- **Memoria:** PSS de todos los procesos de la app, con el documento recién abierto. No cuenta la de la tarjeta gráfica ni la que se añade al trabajar.
- **Abrir:** segundos desde que se lanza hasta que la pantalla enseña lo definitivo.
- **Escribir:** milisegundos desde que se pulsa la tecla hasta que se ve la letra. Las teclas se reparten por todo el ciclo de dibujo de GTK, porque el tiempo depende del momento en que llega cada una. En Leaf, en el capítulo 2 de una novela de 452 páginas; en Petal, en un título de una presentación de 100 diapositivas; en Stem, escribir un número y pasar a la celda siguiente, en una hoja con decenas de miles de filas.
- **Los límites:** salen de medir dos veces la misma versión y ver qué diferencia da el azar en 99 de cada 100 comparaciones de 5 rondas. Cuando una app cambie mucho por dentro, se recalculan con `variacion.py`.

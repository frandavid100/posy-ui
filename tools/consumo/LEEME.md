# Medir la memoria antes de publicar

Compara la memoria de una versión sin publicar de Leaf, Stem o Petal con la de la última publicada, con los mismos documentos y sin tarjeta gráfica. Si la media sube más de un 5 %, no se publica hasta arreglarlo o tener un motivo que lo valga.

```sh
git clone --depth 1 https://github.com/frandavid100/posy-ui /tmp/posy-ui
python3 /tmp/posy-ui/tools/consumo/medir.py leaf --archivo RUTA/Leaf-VERSIÓN-flatpark-x86_64.tar.xz
```

Cambia `leaf` por `stem` o `petal`. `--archivo` admite también una carpeta con `bin` y `share`, compilada en modo release.

- **Resultado:** una tabla por documento y la subida o bajada de la media. Termina con 0 si va bien y con 3 si supera el tope.
- **Si supera el tope:** repite con `--rondas 5`, porque la misma versión medida dos veces puede variar alrededor de un 1,5 %.
- **Capturas:** mira las de `/tmp/vigilar/capturas`. Si la app no enseña el documento, la medida no vale.
- **Dos versiones publicadas:** `medir.py leaf --entre beta.1 beta.2`.
- **Duración:** unos 10 minutos con Leaf y unos 2 con Stem o Petal, más otros 2 la primera vez.

Hace falta Linux x86_64 con Docker, git, curl y Python 3.9 o posterior, y permiso para usar Docker. La primera vez crea un contenedor con Ubuntu 26.10 y baja [los documentos](https://github.com/frandavid100/posy-ui/raw/7dccfd36684c468d9ea780e65fb5f2be8c6b8fe2/tools/consumo/documentos-consumo-1.zip) (26 MB; su origen y sus licencias, en `SOURCES.md`, dentro). Las apps se abren dentro del contenedor, sin red y con un perfil vacío.

Mide la memoria al abrir (PSS de todos los procesos de la app). No mide la de la tarjeta gráfica ni la que se añade al trabajar.

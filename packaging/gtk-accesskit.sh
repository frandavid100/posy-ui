#!/usr/bin/env bash
# Vuelve a compilar la biblioteca de GTK instalada, con AccessKit, y la pone en su sitio.
#
# El GTK de MSYS2 y el de Homebrew vienen sin AccessKit, y sin él los lectores de pantalla de
# Windows y de Mac no ven nada de lo que hay en la ventana. Se usa en la misma versión y con las
# mismas opciones, antes de empaquetar; la app no hay que compilarla de otra manera.
#
# Necesita curl, patch, meson, ninja, sassc y Rust; en MSYS2, también shaderc y vulkan-headers.
#
# Uso: gtk-accesskit.sh CARPETA   (en ella queda la biblioteca hecha: guardarla con actions/cache)
set -euo pipefail
out=$1
mkdir -p "$out"
out=$(cd "$out" && pwd)
version=$(pkg-config --modversion gtk4)
case $(uname -s) in
Darwin)
    # Como los paquetes de Homebrew: que sirva desde la primera versión de este macOS.
    export MACOSX_DEPLOYMENT_TARGET=${MACOSX_DEPLOYMENT_TARGET:-$(sw_vers -productVersion | cut -d. -f1).0}
    installed=$(pkg-config --variable=libdir gtk4)/libgtk-4.1.dylib
    options=(-Dmacos-backend=true -Dx11-backend=false -Dmedia-gstreamer=disabled -Dvulkan=disabled) ;;
*)
    installed=$MINGW_PREFIX/bin/libgtk-4-1.dll
    options=(-Dwin32-backend=true -Dmedia-gstreamer=enabled -Dvulkan=enabled) ;;
esac
name=$(basename "$installed")
made=$out/$version/$name
if [[ ! -f $made ]]; then
    work=$(mktemp -d)
    cd "$work"
    url=https://download.gnome.org/sources/gtk/${version%.*}/gtk-$version
    curl -fsSLO --retry 3 "$url.tar.xz"
    curl -fsSL --retry 3 "$url.sha256sum" | grep "gtk-$version.tar.xz" > sum
    if command -v sha256sum > /dev/null; then sha256sum -c sum; else shasum -a 256 -c sum; fi
    tar -xJf "gtk-$version.tar.xz"
    cd "gtk-$version"
    if [[ $(uname -s) != Darwin ]]; then
        # El mismo arreglo de las letras que lleva el de MSYS2.
        curl -fsSL --retry 3 https://raw.githubusercontent.com/msys2/MINGW-packages/master/mingw-w64-gtk4/001-fix-font-rendering.patch | patch -Np1
    fi
    meson setup build --buildtype=release --wrap-mode=nofallback --force-fallback-for=accesskit-c \
        -Daccesskit=enabled -Daccesskit-c:default_library=static \
        -Dbuild-examples=false -Dbuild-tests=false -Dbuild-testsuite=false -Dbuild-demos=false \
        -Dintrospection=disabled "${options[@]}"
    time ninja -C build "gtk/$name"
    mkdir -p "$out/$version"
    cp "build/gtk/$name" "$made"
    if [[ $(uname -s) == Darwin ]]; then strip -x "$made"; else strip "$made"; fi
fi
ls -lL "$installed" "$made"
chmod u+w "$installed"
if [[ $(uname -s) == Darwin ]]; then
    id=$(otool -D "$installed" | tail -1)
    cat "$made" > "$installed"
    install_name_tool -id "$id" "$installed"
    codesign --force --sign - "$installed"
else
    cp "$made" "$installed"
fi

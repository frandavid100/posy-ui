#!/usr/bin/env python3
"""Monta la app de prueba con Sparkle dentro, firmada «ad hoc» como Leaf, Stem y Petal.

    package.py <binario> <versión> <Sparkle descomprimido> <clave pública> <carpeta> [lanzador]

Usa el GTK de Homebrew del propio Mac: solo sirve para probar la actualización. Con `lanzador`, el
ejecutable es un script que abre la app como proceso hijo, igual que hace Leaf."""
import pathlib
import plistlib
import shutil
import subprocess
import sys

binary, version, sparkle, key, target = sys.argv[1:6]
launcher = "lanzador" in sys.argv[6:]
app = pathlib.Path(target) / "Nota.app"
contents = app / "Contents"
shutil.rmtree(app, ignore_errors=True)
for folder in ("MacOS", "Frameworks", "Resources"):
    (contents / folder).mkdir(parents=True)


def run(*args):
    subprocess.run([str(a) for a in args], check=True)


def sign(path):
    run("codesign", "--force", "--sign", "-", path)


if launcher:
    shutil.copy2(binary, contents / "MacOS/nota-bin")
    script = contents / "MacOS/nota"
    script.write_text('#!/bin/sh\nHERE="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"\n"$HERE/nota-bin" "$@"\nexit $?\n')
    script.chmod(0o755)
else:
    shutil.copy2(binary, contents / "MacOS/nota")

icon = pathlib.Path(target) / "icono"
shutil.rmtree(icon, ignore_errors=True)
(icon / "Nota.iconset").mkdir(parents=True)
(icon / "nota.svg").write_text(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128"><rect x="22" y="10" width="84" height="108" rx="12" fill="#f6d32d"/>'
    '<path d="M38 40h52M38 60h52M38 80h34" stroke="#613583" stroke-width="7" stroke-linecap="round"/></svg>')
for points in (16, 32, 128, 256, 512):
    for scale in (1, 2):
        name = f"icon_{points}x{points}{'@2x' if scale == 2 else ''}.png"
        run("rsvg-convert", "-w", points * scale, "-h", points * scale, "-o", icon / "Nota.iconset" / name, icon / "nota.svg")
run("iconutil", "-c", "icns", "-o", contents / "Resources/Nota.icns", icon / "Nota.iconset")
shutil.rmtree(icon)

# Sin los servicios que solo necesita una app con sandbox, ni las cabeceras.
framework = contents / "Frameworks/Sparkle.framework"
shutil.copytree(pathlib.Path(sparkle) / "Sparkle.framework", framework, symlinks=True)
for name in ("XPCServices", "Headers", "PrivateHeaders", "Modules"):
    (framework / name).unlink(missing_ok=True)
    shutil.rmtree(framework / "Versions/B" / name, ignore_errors=True)

for language in ("en", "es"):
    (contents / f"Resources/{language}.lproj").mkdir()
(contents / "Info.plist").write_bytes(plistlib.dumps({
    "CFBundleName": "Nota", "CFBundleDisplayName": "Nota", "CFBundleIdentifier": "io.github.frandavid100.posy.updates",
    "CFBundleExecutable": "nota", "CFBundleIconFile": "Nota", "CFBundlePackageType": "APPL",
    # Sparkle compara CFBundleVersion: tiene que crecer en cada versión publicada.
    "CFBundleShortVersionString": version, "CFBundleVersion": version,
    # Sin esto, las ventanas de Sparkle salen en inglés.
    "CFBundleDevelopmentRegion": "en", "CFBundleLocalizations": ["en", "es"],
    "LSMinimumSystemVersion": "15.0", "NSHighResolutionCapable": True,
    "SUFeedURL": "http://localhost:8123/appcast.xml", "SUPublicEDKey": key,
    "SUEnableAutomaticChecks": True, "SUVerifyUpdateBeforeExtraction": True, "SURequireSignedFeed": True,
    # Solo para la prueba, que sirve las versiones desde el mismo Mac.
    "NSAppTransportSecurity": {"NSAllowsLocalNetworking": True},
}))
version_folder = framework / "Versions/B"
for part in (version_folder / "Autoupdate", version_folder / "Updater.app", framework, app):
    sign(part)
if launcher:
    # Firmar la app no firma el segundo ejecutable.
    sign(contents / "MacOS/nota-bin")
    sign(app)
run("codesign", "--verify", "--deep", "--strict", app)

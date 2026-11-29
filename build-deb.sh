#!/usr/bin/env bash
# Baut das Paket dist/thisismade-cdp-2-cosmic_<version>_<arch>.deb (Pop!_OS / Ubuntu / Debian)
# Voraussetzung: cargo, clang, pkg-config, libxkbcommon-dev, libwayland-dev, libgstreamer1.0-dev
set -euo pipefail
cd "$(dirname "$0")"

VERSION="${1:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
PKG=thisismade-cdp-2-cosmic
APP_ID=io.github.thisismade.cdp2cosmic
ARCH="$(dpkg --print-architecture)"

if [[ ! -x target/release/$PKG || "${REBUILD:-1}" == 1 ]]; then
  cargo build --release --locked 2>/dev/null || cargo build --release
fi

ROOT="$(mktemp -d)"
trap 'rm -rf "$ROOT"' EXIT
chmod 755 "$ROOT"

install -d "$ROOT/DEBIAN" "$ROOT/usr/bin" "$ROOT/usr/share/applications" "$ROOT/usr/share/metainfo" \
           "$ROOT/usr/share/icons/hicolor/scalable/apps" "$ROOT/usr/share/doc/$PKG"

install -m755 "target/release/$PKG" "$ROOT/usr/bin/$PKG"
install -m644 data/$APP_ID.desktop "$ROOT/usr/share/applications/"
install -m644 data/$APP_ID.metainfo.xml "$ROOT/usr/share/metainfo/"
install -m644 data/$APP_ID.svg "$ROOT/usr/share/icons/hicolor/scalable/apps/"
install -m644 LICENSE "$ROOT/usr/share/doc/$PKG/copyright"

# Bibliotheken automatisch ermitteln (dpkg-shlibdeps), sonst feste Liste
DEPS=""
if command -v dpkg-shlibdeps >/dev/null; then
  W="$(mktemp -d)"
  mkdir -p "$W/debian"
  printf 'Source: %s\n\nPackage: %s\nArchitecture: any\n' "$PKG" "$PKG" > "$W/debian/control"
  DEPS="$(cd "$W" && dpkg-shlibdeps -O --ignore-missing-info -e "$ROOT/usr/bin/$PKG" 2>/dev/null \
          | sed -n 's/^shlibs:Depends=//p' || true)"
  rm -rf "$W"
fi
[[ -n "$DEPS" ]] || DEPS="libc6, libgcc-s1, libglib2.0-0t64 | libglib2.0-0, libgstreamer1.0-0, libxkbcommon0"
DEPS="$DEPS, gstreamer1.0-plugins-base, gstreamer1.0-plugins-good"

SIZE=$(du -sk "$ROOT/usr" | cut -f1)
cat > "$ROOT/DEBIAN/control" <<CTL
Package: $PKG
Version: $VERSION
Section: sound
Priority: optional
Architecture: $ARCH
Installed-Size: $SIZE
Maintainer: Thisismade <noreply@github.com>
Homepage: https://github.com/zc7ryr6ms4-eng/thisismade-CDP-2-COSMIC
Depends: $DEPS
Recommends: gstreamer1.0-plugins-bad, gstreamer1.0-libav, gstreamer1.0-pipewire | gstreamer1.0-pulseaudio, fonts-inter, xdg-desktop-portal-cosmic | xdg-desktop-portal
Suggests: gstreamer1.0-cdparanoia | gstreamer1.0-plugins-ugly
Description: CD-Deck-Musikplayer für den COSMIC-Desktop
 thisismade CDP-2 COSMIC ist die COSMIC-Fassung des thisismade cdp-2
 (Rust, libcosmic, GStreamer): ein Musikplayer, der wie ein professionelles
 CD-Deck funktioniert: drehende Disc zum Scratchen, rotes LED-Display mit
 Pegelanzeige, Tempo-Fader mit Key Lock, drei Memory-Cues, Shuttle-Suchlauf,
 direkte Titelwahl, Wiederholen und Zufall. Spielt Ordner, Dateien,
 Playlists und Audio-CDs. Integriert sich in die COSMIC-Mediensteuerung (MPRIS).
CTL

mkdir -p dist
dpkg-deb --root-owner-group -Zxz --build "$ROOT" "dist/${PKG}_${VERSION}_${ARCH}.deb"
echo "Gebaut: dist/${PKG}_${VERSION}_${ARCH}.deb"
echo "Depends: $DEPS"

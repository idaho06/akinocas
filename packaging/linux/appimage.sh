#!/usr/bin/env bash
# Builds the AppImage inside the Debian 11 container that `just appimage` starts: the binary links
# against Debian 11's glibc, so it runs on every distribution at least that recent.
# Input: the repository mounted at /src, and VERSION, HOST_UID and HOST_GID in the environment.
# Output: /src/target/package/akinocas-$VERSION-x86_64.AppImage, owned by the host user.
set -euo pipefail
: "${VERSION:?}" "${HOST_UID:?}" "${HOST_GID:?}"

# appimagetool publishes only a rolling "continuous" build, so the download is pinned by checksum.
tool_url=https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
tool_sha256=e8c1169c4af66c3184d7ee110713d4be04befe671fa358e2c1591ee840553b03
tool=/src/target/appimage-tools/appimagetool-x86_64.AppImage

apt-get update -qq
apt-get install -y -qq --no-install-recommends squashfs-tools >/dev/null

mkdir -p "$(dirname "$tool")"
if ! echo "$tool_sha256  $tool" | sha256sum --check --quiet 2>/dev/null; then
    curl -fsSL -o "$tool" "$tool_url"
    echo "$tool_sha256  $tool" | sha256sum --check --quiet
fi
chmod +x "$tool"

# rustup installs the toolchain pinned by rust-toolchain.toml only on request.
rustup toolchain install --profile minimal

export CARGO_TARGET_DIR=/src/target/appimage
cargo build --release --locked -p acas-app

appdir=$CARGO_TARGET_DIR/AppDir
rm -rf "$appdir"
install -D -m 755 "$CARGO_TARGET_DIR/release/acas-app" "$appdir/usr/bin/akinocas"
install -D -m 644 /src/packaging/linux/akinocas.desktop "$appdir/usr/share/applications/akinocas.desktop"
install -D -m 644 /src/packaging/linux/akinocas.xml "$appdir/usr/share/mime/packages/akinocas.xml"
install -D -m 644 /src/packaging/linux/akinocas.png "$appdir/usr/share/icons/hicolor/256x256/apps/akinocas.png"
licenses=$appdir/usr/share/licenses/akinocas
install -D -m 644 /src/LICENSE "$licenses/LICENSE"
install -D -m 644 /src/target/THIRD-PARTY-NOTICES.html "$licenses/THIRD-PARTY-NOTICES.html"
install -D -m 644 /src/crates/acas-app/assets/fonts/LICENSES.md "$licenses/ui-fonts/LICENSES.md"
install -D -m 644 /src/crates/acas-app/assets/fonts/Noto-OFL.txt "$licenses/ui-fonts/Noto-OFL.txt"
for file in /src/crates/acas-render/assets/fonts/*.md /src/crates/acas-render/assets/fonts/*.txt; do
    install -D -m 644 "$file" "$licenses/math-fonts/$(basename "$file")"
done

# The AppImage root holds the desktop file and the icon the format requires, and AppRun.
cp /src/packaging/linux/akinocas.desktop "$appdir/akinocas.desktop"
cp /src/packaging/linux/akinocas.png "$appdir/akinocas.png"
ln -s akinocas.png "$appdir/.DirIcon"
ln -s usr/bin/akinocas "$appdir/AppRun"

mkdir -p /src/target/package
output=/src/target/package/akinocas-$VERSION-x86_64.AppImage
ARCH=x86_64 "$tool" --appimage-extract-and-run "$appdir" "$output"

chown -R "$HOST_UID:$HOST_GID" /src/target/appimage /src/target/appimage-tools /src/target/package

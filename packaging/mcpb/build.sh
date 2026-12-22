#!/usr/bin/env bash
# Packs the MCP bundle and writes the MCP Registry server.json into target/package.
# Input: VERSION in the environment, both release binaries and the third-party notices.
set -euo pipefail
: "${VERSION:?}"

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"

linux_bin=target/appimage/release/acas-app
windows_bin=target/package/akinocas.exe
notices=target/THIRD-PARTY-NOTICES.html

[ -f "$linux_bin" ] || { echo "error: $linux_bin is missing; run 'just appimage' to build it" >&2; exit 1; }
[ -f "$windows_bin" ] || { echo "error: $windows_bin is missing; copy target\\release\\acas-app.exe there, built by 'just release' on Windows" >&2; exit 1; }
[ -f "$notices" ] || { echo "error: $notices is missing; run 'just notices' to generate it" >&2; exit 1; }

stage=target/mcpb
rm -rf "$stage"
mkdir -p "$stage/server" "$stage/licenses/ui-fonts" "$stage/licenses/math-fonts" target/package

# Only @VERSION@ is substituted; ${__dirname} stays literal for the MCP client to expand.
sed "s|@VERSION@|$VERSION|g" packaging/mcpb/manifest.json > "$stage/manifest.json"
install -m 755 "$linux_bin" "$stage/server/akinocas"
install -m 644 "$windows_bin" "$stage/server/akinocas.exe"
install -m 644 LICENSE "$stage/licenses/LICENSE"
install -m 644 "$notices" "$stage/licenses/THIRD-PARTY-NOTICES.html"
install -m 644 crates/acas-app/assets/fonts/LICENSES.md crates/acas-app/assets/fonts/Noto-OFL.txt "$stage/licenses/ui-fonts/"
for file in crates/acas-render/assets/fonts/*.md crates/acas-render/assets/fonts/*.txt; do
    install -m 644 "$file" "$stage/licenses/math-fonts/"
done

bundle=target/package/akinocas-$VERSION.mcpb
npx --yes @anthropic-ai/mcpb@2.1.2 pack "$stage" "$bundle"

sha256=$(sha256sum "$bundle" | cut -d' ' -f1)
sed -e "s|@VERSION@|$VERSION|g" -e "s|@SHA256@|$sha256|g" packaging/mcpb/server.json > target/package/server.json

#!/usr/bin/env bash
# Run from a checkout. All runtime files (incl. both extensions) ship together.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -sm) == 'Linux x86_64' ]] || { echo 'Expected Linux x86_64' >&2; exit 1; }
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
[[ -n $version ]]
name="lumina-v${version}-linux-x86_64"
cargo build --locked --release
python3 browser/package.py
mkdir -p target/dist
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
root="$stage/$name"
mkdir -p "$root/assets/fonts" "$root/browser"
install -m755 target/release/lumina install.sh uninstall.sh "$root/"
cp LICENSE README.md "$root/"
cp assets/icon{,-256}.png "$root/assets/"
cp assets/fonts/Noto-LICENSE.txt "$root/assets/fonts/"
cp browser/{README.md,install.py,chromium.pub,package.py,background.js,open.js,open.html} "$root/browser/"
for family in firefox chromium; do
    mkdir "$root/browser/$family"
    cp browser/"$family"/{background.js,icon.png,manifest.json,open.html,open.js} "$root/browser/$family/"
done
tar -C "$stage" -czf "target/dist/$name.tar.gz" "$name"
extension_version=$(python3 -c 'import json; print(json.load(open("browser/firefox/manifest.json"))["version"])')
(
    cd target/dist
    files=("$name.tar.gz")
    xpi="lumina-firefox-$extension_version.xpi"
    if [[ -f $xpi ]]; then files+=("$xpi"); fi
    sha256sum "${files[@]}" > SHA256SUMS
)
echo "target/dist/$name.tar.gz"

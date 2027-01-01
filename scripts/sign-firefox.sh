#!/usr/bin/env bash
# Mozilla signs the Firefox add-on, not the native player or the Chromium build.
set +x
set -euo pipefail
cd "$(dirname "$0")/.."
case ${1:-} in
    ''|--build-only) ;;
    *) echo 'Usage: ./scripts/sign-firefox.sh [--build-only]' >&2; exit 2 ;;
esac
umask 077
issuer=${WEB_EXT_API_KEY:-}
secret=${WEB_EXT_API_SECRET:-}
unset WEB_EXT_API_KEY WEB_EXT_API_SECRET
out="$PWD/target/firefox"
mkdir -p "$out"
python3 browser/package.py
version=$(python3 -c 'import json; print(json.load(open("browser/firefox/manifest.json"))["version"])')
# Stage only release files: never upload local config, logs or credentials.
src=$(mktemp -d)
trap 'rm -rf "$src"' EXIT
cp browser/firefox/{background.js,icon.png,manifest.json,open.html,open.js} "$src/"
cli="$out/tool/node_modules/.bin/web-ext"
if [[ ! -x $cli ]] || [[ $("$cli" --version) != 10.10.0 ]]; then
    npm install --prefix "$out/tool" --ignore-scripts --no-audit --no-fund --save-exact web-ext@10.10.0
fi
options=(--no-config-discovery --source-dir "$src" --artifacts-dir "$out")
"$cli" lint "${options[@]}" --warnings-as-errors
if [[ ${1:-} == --build-only ]]; then
    "$cli" build "${options[@]}" --overwrite-dest --filename "lumina-firefox-$version-unsigned.zip"
    exit
fi
if [[ -z $issuer || -z $secret ]]; then
    echo 'Mozilla: https://addons.mozilla.org/developers/addon/api/key/'
    [[ -t 0 ]] || { echo 'Run in a terminal or set WEB_EXT_API_KEY and WEB_EXT_API_SECRET.' >&2; exit 1; }
    read -rs -p 'JWT issuer: ' issuer; echo
    read -rs -p 'JWT secret: ' secret; echo
fi
[[ -n $issuer && -n $secret ]] || { echo 'Both credentials are required.' >&2; exit 1; }
# Only web-ext sign receives the credentials. No secrets in command arguments.
env_base='https://addons.mozilla.org/api/v5/'
WEB_EXT_API_KEY="$issuer" WEB_EXT_API_SECRET="$secret" "$cli" sign "${options[@]}" \
    --amo-base-url "$env_base" --channel unlisted --approval-timeout 600000

#!/usr/bin/env bash
# Builds NurGit in a container (Podman or Docker) and exports the results to ./out
# It uses Podman if present, otherwise Docker. To force it: ENGINE=docker ./scripts/build-linux.sh
set -euo pipefail
cd "$(dirname "$0")/.."

ENGINE="${ENGINE:-$(command -v podman || command -v docker || true)}"
[ -n "$ENGINE" ] || { echo "Neither podman nor docker found in the PATH" >&2; exit 1; }
IMAGE=nurgit-build
CONTAINER=nurgit-export

cleanup() { "$ENGINE" rm -f "$CONTAINER" >/dev/null 2>&1 || true; }
trap cleanup EXIT

echo "==> Engine: $ENGINE"

echo "==> Tests of the Rust crates"
"$ENGINE" build --target test .

echo "==> Build of the app"
"$ENGINE" build --target build -t "$IMAGE" .

echo "==> Copying the results to ./out"
rm -rf out
mkdir out
cleanup
"$ENGINE" create --name "$CONTAINER" "$IMAGE" /bin/true >/dev/null
"$ENGINE" cp "$CONTAINER:/out/." out/

echo
echo "Done. Results in ./out:"
find out -maxdepth 3 -type f \( -name '*.AppImage' -o -name '*.deb' -o -name '*.rpm' -o -name 'nurgit' \) | sort

#!/usr/bin/env bash
# NurGit development in a container (Podman or Docker): nothing to install on the system but the engine.
#   ./scripts/dev.sh check            fmt, ESLint, tsc, vitest, clippy (also of the Tauri crate), Rust tests (like the CI)
#   ./scripts/dev.sh ui [--only area] the UI test in Chromium, with fixtures made from real git output (tools/ui-test)
#   ./scripts/dev.sh gui [port]       the full app (`npm run tauri dev`) on your X11 desktop; the development server
#                                     listens on 1430, or on the port given (to run two of them, or next to NurDiff)
#   ./scripts/dev.sh package          .deb and AppImage, in target/release/bundle
#   ./scripts/dev.sh icons            regenerates src-tauri/icons from app-icon.png
#   ./scripts/dev.sh shell            shell in the container
#   ./scripts/dev.sh run <command>    any command, for example `run cargo test -p nurgit-git`
#   ./scripts/dev.sh image            (re)builds the image
# The repository is mounted at /src; target/ and node_modules/ stay in the project folder.
# Cargo and npm caches and the container's "home" live in ~/.cache/nurgit-dev (NURGIT_DEV_CACHE).
# The `gui` command mounts your home READ-ONLY at the same path (to open your repositories)
# and uses your X11 server. To force the engine: ENGINE=docker.
set -euo pipefail
cd "$(dirname "$0")/.."
ENGINE="${ENGINE:-$(command -v podman || command -v docker || true)}"
[ -n "$ENGINE" ] || { echo "Neither podman nor docker found in the PATH" >&2; exit 1; }
IMAGE=nurgit-dev
CACHE="${NURGIT_DEV_CACHE:-$HOME/.cache/nurgit-dev}"
mkdir -p "$CACHE/cargo" "$CACHE/npm" "$CACHE/home"

build_image() { "$ENGINE" build --target dev -t "$IMAGE" .; }
"$ENGINE" image exists "$IMAGE" 2>/dev/null || "$ENGINE" image inspect "$IMAGE" >/dev/null 2>&1 || build_image

args=(--rm --workdir /src -v "$PWD:/src" -v "$CACHE:/cache"
      -e HOME=/cache/home -e CARGO_HOME=/cache/cargo -e npm_config_cache=/cache/npm
      --security-opt label=disable)
# Podman rootless: l'utente del container (root) coincide con te sull'host, quindi i file
# creati nel repository sono tuoi. --userns=keep-id si blocca su alcuni sistemi: NURGIT_KEEP_ID=1 per usarlo.
if [ "$(basename "$ENGINE")" = podman ]; then
  [ -n "${NURGIT_KEEP_ID:-}" ] && args+=(--userns=keep-id)
else
  args+=(--user "$(id -u):$(id -g)")
fi
[ -t 0 ] && args+=(-it)

run() { "$ENGINE" run "${args[@]}" "$IMAGE" "$@"; }
in_ci() { run bash -c "[ -d node_modules ] || npm ci; $*"; }

cmd="${1:-shell}"; [ $# -gt 0 ] && shift
case "$cmd" in
    image) build_image ;;
    shell) run bash ;;
    run)   [ $# -gt 0 ] || { echo "Usage: $0 run <command>" >&2; exit 1; }; run "$@" ;;
    icons) run python3 scripts/make-icons.py ;;
    check)
        in_ci 'set -e
            cargo fmt --all --check
            npm run lint
            npx tsc --noEmit
            npx vitest run
            npm run build   # creates dist/, which the Tauri crate reads at compile time
            cargo clippy --workspace --all-targets -- -D warnings
            cargo test --workspace' ;;
    ui) in_ci "./tools/ui-test/run.sh $*" ;;
    package) in_ci 'npm run tauri build' ;;
    gui)
        [ -n "${DISPLAY:-}" ] || { echo "DISPLAY is not set: an X11 session is needed" >&2; exit 1; }
        port="${1:-1430}"
        [[ "$port" =~ ^[0-9]+$ ]] && (( port >= 1024 && port <= 65535 )) || { echo "Not a port: $port (1024-65535)" >&2; exit 1; }
        xauth="${XAUTHORITY:-$HOME/.Xauthority}"
        args+=(--network=host --ipc=host -v /tmp/.X11-unix:/tmp/.X11-unix
               -v "$HOME:$HOME:ro" -e DISPLAY -e GDK_BACKEND=x11 -e NO_AT_BRIDGE=1
               -e WEBKIT_DISABLE_DMABUF_RENDERER="${WEBKIT_DISABLE_DMABUF_RENDERER:-1}")
        [ -f "$xauth" ] && args+=(-v "$xauth:/cache/Xauthority:ro" -e XAUTHORITY=/cache/Xauthority)
        [ -d /dev/dri ] && args+=(--device /dev/dri)
        # The session bus of the desktop: "Show in file manager" asks the file manager of the host.
        bus="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/bus"
        [ -S "$bus" ] && args+=(-v "$bus:/cache/session-bus" -e DBUS_SESSION_BUS_ADDRESS=unix:path=/cache/session-bus)
        # The container shares the network of the host: the port must be free there too.
        in_ci "node scripts/dev-config.mjs $port > /tmp/nurgit-dev.json && NURGIT_DEV_PORT=$port npm run tauri -- dev --config /tmp/nurgit-dev.json" ;;
    *) sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'; exit 1 ;;
esac

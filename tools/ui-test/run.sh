#!/usr/bin/env bash
# UI test in Chromium. Run it in the container: ./scripts/dev.sh ui
# 1. nurgit-fixgen builds a repository with every kind of change and writes what git says about it (JSON)
# 2. Vite builds the interface and a static server serves it
# 3. ui_test.py drives Chromium with a simulated Tauri bridge that answers with the fixture
set -euo pipefail
cd "$(dirname "$0")/../.."
OUT="${UI_TEST_OUT:-tools/ui-test/out}"
mkdir -p "$OUT/shots"
cargo run -q -p nurgit-fixgen -- "$OUT/fixture.json"
npm run build >/dev/null
python3 -m http.server 4173 --directory dist >/dev/null 2>&1 &
SERVER=$!
trap 'kill $SERVER 2>/dev/null || true' EXIT
sleep 1
python3 tools/ui-test/ui_test.py --fixture "$OUT/fixture.json" --url http://localhost:4173/ --shots "$OUT/shots" "$@"

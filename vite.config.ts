import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import { execSync } from "node:child_process";
import { readFileSync } from "node:fs";

/** The commit and the date of the build, for the About dialog. Without git (or outside a repository): "unknown". */
function commit(): string {
  try {
    return execSync("git rev-parse --short HEAD", { stdio: ["ignore", "pipe", "ignore"] }).toString().trim() || "unknown";
  } catch {
    return "unknown";
  }
}
const version = (JSON.parse(readFileSync("package.json", "utf8")) as { version: string }).version;

// The port of the development server: 1430 (tauri.conf.json points there), or the one in NURGIT_DEV_PORT, which
// `./scripts/dev.sh gui <port>` sets together with the address Tauri opens. Not the 1420 of NurDiff: both can run at once.
const port = Number(process.env.NURGIT_DEV_PORT) || 1430;

export default defineConfig({
  plugins: [react()],
  define: {
    __APP_VERSION__: JSON.stringify(version),
    __BUILD_COMMIT__: JSON.stringify(commit()),
    __BUILD_DATE__: JSON.stringify(new Date().toISOString().slice(0, 10)),
  },
  clearScreen: false,
  server: {
    port,
    strictPort: true,
    // Only the interface is watched: the builds of Rust (thousands of files) would use up the watchers of the system.
    watch: { ignored: ["**/target/**", "**/out/**", "**/dist/**", "**/dev-local/**", "**/tools/ui-test/out/**", "**/src-tauri/gen/**"] },
  },
  // Tests of the pure logic of the UI (src/lib, src/i18n), without a browser
  test: {
    environment: "node",
    include: ["src/**/*.test.ts"],
    // `npm run coverage`: what the unit tests reach. The components are tried by the UI test in Chromium (tools/ui-test),
    // so they show as not reached here; `include` lists every file, so that none is left out of the numbers.
    coverage: {
      provider: "v8",
      include: ["src/**/*.{ts,tsx}"],
      exclude: ["src/**/*.test.ts", "src/main.tsx", "src/vite-env.d.ts"],
      reporter: ["text-summary", "text"],
    },
  },
});

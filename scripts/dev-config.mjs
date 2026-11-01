// What `tauri dev` must change to use another port of the development server: the address it opens and the policy of
// the page in development, which names that port. Printed as JSON, for `tauri dev --config`.
// Usage: node scripts/dev-config.mjs <port>
import { readFileSync } from "node:fs";

const port = Number(process.argv[2]);
if (!Number.isInteger(port) || port < 1024 || port > 65535) {
  console.error(`not a port: ${process.argv[2] ?? ""} (1024–65535)`);
  process.exit(1);
}
const conf = JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8"));
const base = new URL(conf.build.devUrl).port;
const devCsp = conf.app.security.devCsp.replaceAll(`localhost:${base}`, `localhost:${port}`);
console.log(JSON.stringify({ build: { devUrl: `http://localhost:${port}` }, app: { security: { devCsp } } }));

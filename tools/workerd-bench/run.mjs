// Usage: node tools/workerd-bench/run.mjs a.wasm b.wasm input.txt [rounds=3] [k=100] [n=60]
// A/B of two modules inside Cloudflare's workerd (run locally on 127.0.0.1, nothing is
// deployed or sent anywhere). Needs `npm ci --prefix tools/workerd-bench` once.
import { mkdirSync, copyFileSync, writeFileSync } from "node:fs";
import { spawn } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
const [a, b, input, rounds = 3, k = 100, n = 60] = process.argv.slice(2);
const here = dirname(fileURLToPath(import.meta.url)), out = join(here, "out");
mkdirSync(out, { recursive: true });
copyFileSync(a, join(out, "a.wasm")); copyFileSync(b, join(out, "b.wasm"));
copyFileSync(input, join(out, "input.bin")); copyFileSync(join(here, "bench.js"), join(out, "bench.js"));
const port = 8790 + Math.floor(Math.random() * 1000);
writeFileSync(join(out, "bench.capnp"), `using Workerd = import "/workerd/workerd.capnp";
const config :Workerd.Config = (
  services = [ (name = "main", worker = .w) ],
  sockets = [ (name = "http", address = "127.0.0.1:${port}", http = (), service = "main") ],
);
const w :Workerd.Worker = (
  modules = [
    (name = "bench.js", esModule = embed "bench.js"),
    (name = "a.wasm", wasm = embed "a.wasm"),
    (name = "b.wasm", wasm = embed "b.wasm"),
    (name = "input.bin", data = embed "input.bin"),
  ],
  compatibilityDate = "2026-11-01",
);
`);
const wd = spawn(join(here, "node_modules/.bin/workerd"), ["serve", join(out, "bench.capnp")], { stdio: "inherit" });
try {
  for (let i = 0; ; i++) {
    try { await fetch(`http://127.0.0.1:${port}/?k=1&n=2`); break; }
    catch (e) { if (i > 100) throw e; await new Promise(r => setTimeout(r, 100)); }
  }
  for (let r = 0; r < rounds; r++)
    process.stdout.write(await (await fetch(`http://127.0.0.1:${port}/?k=${k}&n=${n}`)).text());
} finally { wd.kill(); }

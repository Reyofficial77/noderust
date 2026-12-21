"use strict";

const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");

const pkgRoot = path.resolve(__dirname, "..");

function findOnPath(exeName) {
  const pathEnv = process.env.PATH || "";
  const dirs = pathEnv.split(path.delimiter).filter(Boolean);
  for (const dir of dirs) {
    const candidate = path.join(dir, exeName);
    if (!fs.existsSync(candidate)) continue;
    // Skip npm-generated wrapper shims to prevent recursion
    const lower = candidate.toLowerCase();
    if (lower.endsWith(".cmd") || lower.endsWith(".ps1") || lower.endsWith(".bat")) {
      continue;
    }
    const stat = fs.statSync(candidate);
    if (!stat.isFile()) continue;
    if (lower.includes(`${path.sep}node_modules${path.sep}`)) continue;
    return candidate;
  }
  return null;
}

function resolveBinary(baseName, envVar) {
  const exeName = process.platform === "win32" ? `${baseName}.exe` : baseName;

  if (envVar && process.env[envVar] && fs.existsSync(process.env[envVar])) {
    return process.env[envVar];
  }

  const candidates = [
    path.join(pkgRoot, "bin", "native", exeName),
    path.join(pkgRoot, "target", "release", exeName),
    path.join(pkgRoot, "target", "debug", exeName),
  ];
  for (const cand of candidates) {
    if (fs.existsSync(cand)) return cand;
  }

  return findOnPath(exeName);
}

function runBinary(baseName, envVar, args) {
  const bin = resolveBinary(baseName, envVar);
  if (!bin) {
    console.error(
      `Error: Native binary '${baseName}' was not found.\n` +
        `Try reinstalling with \`npm install -g @noderust/cli\`, build from source with \`cargo build --release --workspace\`, ` +
        `or set ${envVar} to the binary path.`
    );
    process.exit(1);
  }
  const result = spawnSync(bin, args, { stdio: "inherit" });
  if (result.error) {
    console.error(`Error launching '${bin}': ${result.error.message}`);
    process.exit(1);
  }
  process.exit(result.status === null ? 1 : result.status);
}

module.exports = { resolveBinary, runBinary };

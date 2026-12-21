"use strict";

const fs = require("fs");
const os = require("os");
const path = require("path");
const { spawnSync } = require("child_process");
const {
  defaultNativeDir,
  ensureNativeBinaries,
  getFallbackBinDir,
} = require("./download-binary");

const pkgRoot = path.resolve(__dirname, "..");

function candidateRelPaths(baseName) {
  if (process.platform === "win32") {
    if (baseName === "node-rust-src") {
      return ["node-rust-src.exe", "NodeRust-SRC.exe"];
    }
    return [`${baseName}.exe`];
  }
  if (baseName === "node-rust-src") {
    return [
      "node-rust-src",
      path.join("NodeRust-SRC.app", "Contents", "MacOS", "node-rust-src"),
    ];
  }
  return [baseName];
}

function findOnPath(exeNames) {
  const pathEnv = process.env.PATH || "";
  const dirs = pathEnv.split(path.delimiter).filter(Boolean);
  for (const dir of dirs) {
    for (const exeName of exeNames) {
      const candidate = path.join(dir, exeName);
      if (!fs.existsSync(candidate)) continue;
      // Skip npm-generated wrapper shims to prevent recursion
      const lower = candidate.toLowerCase();
      if (lower.endsWith(".cmd") || lower.endsWith(".ps1") || lower.endsWith(".bat")) {
        continue;
      }
      if (lower.includes(`${path.sep}node_modules${path.sep}`)) continue;
      try {
        if (fs.statSync(candidate).isFile()) return candidate;
      } catch (_) {}
    }
  }
  return null;
}

function resolveBinary(baseName, envVar) {
  if (envVar && process.env[envVar] && fs.existsSync(process.env[envVar])) {
    return process.env[envVar];
  }

  const rels = candidateRelPaths(baseName);
  const roots = [
    defaultNativeDir,
    getFallbackBinDir(),
    path.join(pkgRoot, "target", "release"),
    path.join(pkgRoot, "target", "debug"),
    path.join(os.homedir(), ".cargo", "bin"),
  ];
  if (process.env.PREFIX) {
    roots.push(path.join(process.env.PREFIX, "bin"));
  }

  for (const root of roots) {
    for (const rel of rels) {
      const cand = path.join(root, rel);
      if (fs.existsSync(cand)) return cand;
    }
  }

  return findOnPath(rels);
}

async function runBinary(baseName, envVar, args) {
  let bin = resolveBinary(baseName, envVar);
  if (!bin && process.env.NODERUST_SKIP_DOWNLOAD !== "1") {
    console.error(
      "[@noderust/cli] Native binary not cached yet — downloading prebuilt release..."
    );
    try {
      await ensureNativeBinaries({ quiet: false });
      bin = resolveBinary(baseName, envVar);
    } catch (err) {
      console.error(`[@noderust/cli] Auto-download failed: ${err.message}`);
    }
  }
  if (!bin) {
    console.error(
      `Error: Native binary '${baseName}' was not found.\n` +
        "Try reinstalling with `npm install -g @noderust/cli --allow-scripts=@noderust/cli --foreground-scripts`, " +
        `build from source with \`cargo build --release --workspace\`, or set ${envVar} to the binary path.`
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

module.exports = { candidateRelPaths, resolveBinary, runBinary };

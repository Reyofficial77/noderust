"use strict";

const fs = require("fs");
const https = require("https");
const os = require("os");
const path = require("path");
const { spawnSync } = require("child_process");

const pkgRoot = path.resolve(__dirname, "..");
const pkg = require(path.join(pkgRoot, "package.json"));
const defaultNativeDir = path.join(pkgRoot, "bin", "native");

function getConfigHome() {
  return process.env.NODERUST_HOME
    ? path.resolve(process.env.NODERUST_HOME)
    : path.join(os.homedir(), ".noderust");
}

function getFallbackBinDir() {
  return path.join(getConfigHome(), "bin");
}

function isTermux() {
  return (
    process.platform === "android" ||
    Boolean(process.env.TERMUX_VERSION) ||
    (process.env.PREFIX || "").includes("com.termux")
  );
}

function platformAsset() {
  const { platform, arch } = process;
  if (platform === "win32" && arch === "x64") return "noderust-windows-x86_64.zip";
  if (platform === "linux" && arch === "x64") return "noderust-linux-x86_64.tar.gz";
  if (platform === "darwin" && arch === "arm64") return "noderust-macos-arm64.tar.gz";
  if (platform === "darwin" && arch === "x64") return "noderust-macos-x86_64.tar.gz";
  if (platform === "android" && arch === "arm64") return "noderust-android-arm64.tar.gz";
  return null;
}

function canWriteDir(dir) {
  try {
    fs.mkdirSync(dir, { recursive: true });
    const probe = path.join(dir, `.write-probe-${process.pid}`);
    fs.writeFileSync(probe, "");
    fs.unlinkSync(probe);
    return true;
  } catch (_) {
    return false;
  }
}

function downloadFile(url, destPath, redirectsLeft = 5) {
  return new Promise((resolve, reject) => {
    const req = https.get(
      url,
      { headers: { "User-Agent": "@noderust/cli" } },
      (res) => {
        if (
          res.statusCode >= 300 &&
          res.statusCode < 400 &&
          res.headers.location &&
          redirectsLeft > 0
        ) {
          res.resume();
          resolve(downloadFile(res.headers.location, destPath, redirectsLeft - 1));
          return;
        }
        if (res.statusCode !== 200) {
          res.resume();
          reject(new Error(`HTTP ${res.statusCode} for ${url}`));
          return;
        }
        const file = fs.createWriteStream(destPath);
        res.pipe(file);
        file.on("finish", () => file.close(() => resolve(destPath)));
        file.on("error", reject);
      }
    );
    req.setTimeout(30000, () => {
      req.destroy(new Error("Download timed out"));
    });
    req.on("error", reject);
  });
}

function extractArchive(archivePath, outDir) {
  fs.mkdirSync(outDir, { recursive: true });
  if (archivePath.endsWith(".zip")) {
    const psCmd = `Expand-Archive -Path '${archivePath.replace(/'/g, "''")}' -DestinationPath '${outDir.replace(/'/g, "''")}' -Force`;
    const res = spawnSync("powershell", ["-NoProfile", "-Command", psCmd], {
      stdio: "inherit",
    });
    if (res.status !== 0) {
      throw new Error(`Failed to extract zip archive (exit ${res.status})`);
    }
    return;
  }
  const res = spawnSync("tar", ["-xzf", archivePath, "-C", outDir], {
    stdio: "inherit",
  });
  if (res.status !== 0) {
    throw new Error(`Failed to extract tar.gz archive (exit ${res.status})`);
  }
  const chmodTargets = [
    "node-rust",
    "node-rust-src",
    path.join("NodeRust-SRC.app", "Contents", "MacOS", "node-rust"),
    path.join("NodeRust-SRC.app", "Contents", "MacOS", "node-rust-src"),
  ];
  for (const rel of chmodTargets) {
    const full = path.join(outDir, rel);
    if (fs.existsSync(full)) {
      try {
        fs.chmodSync(full, 0o755);
      } catch (_) {}
    }
  }
}

function releaseUrls(asset) {
  return [
    `https://github.com/Reyofficial77/noderust/releases/download/v${pkg.version}/${asset}`,
    `https://github.com/Reyofficial77/noderust/releases/latest/download/${asset}`,
  ];
}

async function ensureNativeBinaries(options = {}) {
  const { quiet = false, targetDir = null } = options;
  if (process.env.NODERUST_SKIP_DOWNLOAD === "1") {
    return null;
  }

  const asset = platformAsset();
  if (!asset) {
    if (isTermux()) {
      throw new Error(
        "Termux (Android) detected. Build CLI-only (no X11/GTK needed):\n" +
          "  pkg install rust clang\n" +
          "  cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli"
      );
    }
    throw new Error(
      `No prebuilt binary for ${process.platform}/${process.arch}. Build from source with Cargo.`
    );
  }

  let outDir = targetDir;
  if (!outDir) {
    outDir = canWriteDir(defaultNativeDir) ? defaultNativeDir : getFallbackBinDir();
  }
  fs.mkdirSync(outDir, { recursive: true });

  const tmpFile = path.join(os.tmpdir(), `noderust-${process.pid}-${Date.now()}-${asset}`);
  let lastErr = null;
  try {
    for (const url of releaseUrls(asset)) {
      try {
        if (!quiet) {
          console.log(`[@noderust/cli] Downloading ${asset} from ${url} ...`);
        }
        await downloadFile(url, tmpFile);
        extractArchive(tmpFile, outDir);
        if (!quiet) {
          console.log(`[@noderust/cli] Installed native binaries into ${outDir}`);
        }
        return outDir;
      } catch (err) {
        lastErr = err;
        try {
          if (fs.existsSync(tmpFile)) fs.unlinkSync(tmpFile);
        } catch (_) {}
      }
    }
    if (isTermux()) {
      // On Termux (Android), attempt local CLI-only cargo build if inside repo checkout
      if (fs.existsSync(path.join(pkgRoot, "Cargo.toml"))) {
        const buildRes = spawnSync("cargo", ["build", "--release", "-p", "node-rust-cli"], {
          cwd: pkgRoot,
          stdio: "inherit",
        });
        if (buildRes.status === 0) {
          return path.join(pkgRoot, "target", "release");
        }
      }
      throw new Error(
        "Termux (Android) detected and no Android prebuilt release is available yet.\n" +
          "Build CLI-only directly on Termux (no X11/GTK required):\n" +
          "  pkg install rust clang\n" +
          "  cargo install --git https://github.com/Reyofficial77/noderust.git node-rust-cli"
      );
    }
    throw lastErr || new Error(`Failed to download ${asset}`);
  } finally {
    try {
      if (fs.existsSync(tmpFile)) fs.unlinkSync(tmpFile);
    } catch (_) {}
  }
}

module.exports = {
  defaultNativeDir,
  ensureNativeBinaries,
  getConfigHome,
  getFallbackBinDir,
  isTermux,
  platformAsset,
};

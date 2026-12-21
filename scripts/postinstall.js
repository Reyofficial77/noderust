"use strict";

const fs = require("fs");
const https = require("https");
const os = require("os");
const path = require("path");
const readline = require("readline");
const { spawnSync } = require("child_process");

const pkgRoot = path.resolve(__dirname, "..");
const pkg = require(path.join(pkgRoot, "package.json"));
const nativeDir = path.join(pkgRoot, "bin", "native");

const configHome = process.env.NODERUST_HOME
  ? path.resolve(process.env.NODERUST_HOME)
  : path.join(os.homedir(), ".noderust");
const configPath = path.join(configHome, "config.json");
const serversPath = path.join(configHome, "servers.json");

const DEFAULTS = {
  host: "127.0.0.1",
  port: 7070,
  default_export_format: "nodest",
  workspace: "",
};

function platformAsset() {
  const { platform, arch } = process;
  if (platform === "win32" && arch === "x64") return "noderust-windows-x86_64.zip";
  if (platform === "linux" && arch === "x64") return "noderust-linux-x86_64.tar.gz";
  if (platform === "darwin" && arch === "arm64") return "noderust-macos-arm64.tar.gz";
  if (platform === "darwin" && arch === "x64") return "noderust-macos-x86_64.tar.gz";
  return null;
}

function downloadFile(url, destPath, redirectsLeft = 5) {
  return new Promise((resolve, reject) => {
    const req = https.get(
      url,
      { headers: { "User-Agent": "@noderust/cli-postinstall" } },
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
    req.setTimeout(15000, () => {
      req.destroy(new Error("Download timed out"));
    });
    req.on("error", reject);
  });
}

function extractArchive(archivePath, outDir) {
  fs.mkdirSync(outDir, { recursive: true });
  if (archivePath.endsWith(".zip")) {
    const res = spawnSync(
      "powershell",
      [
        "-NoProfile",
        "-Command",
        `Expand-Archive -Path '${archivePath.replace(/'/g, "''")}' -DestinationPath '${outDir.replace(/'/g, "''")}' -Force`,
      ],
      { stdio: "inherit" }
    );
    if (res.status !== 0) {
      throw new Error(`Failed to extract zip archive (exit ${res.status})`);
    }
    return;
  }
  const res = spawnSync("tar", ["-xzf", archivePath, "-C", outDir], { stdio: "inherit" });
  if (res.status !== 0) {
    throw new Error(`Failed to extract tar.gz archive (exit ${res.status})`);
  }
  for (const binName of ["node-rust", "node-rust-src"]) {
    const full = path.join(outDir, binName);
    if (fs.existsSync(full)) {
      try {
        fs.chmodSync(full, 0o755);
      } catch (_) {}
    }
  }
}

function loadExistingConfig() {
  try {
    if (fs.existsSync(configPath)) {
      const raw = JSON.parse(fs.readFileSync(configPath, "utf-8"));
      if (raw && typeof raw === "object") {
        return {
          host: typeof raw.host === "string" && raw.host.trim() ? raw.host.trim() : DEFAULTS.host,
          port:
            Number.isInteger(Number(raw.port)) && Number(raw.port) >= 1 && Number(raw.port) <= 65535
              ? Number(raw.port)
              : DEFAULTS.port,
          default_export_format:
            typeof raw.default_export_format === "string" && raw.default_export_format.trim()
              ? raw.default_export_format.trim().replace(/^\./, "").toLowerCase()
              : DEFAULTS.default_export_format,
          workspace: typeof raw.workspace === "string" ? raw.workspace.trim() : DEFAULTS.workspace,
        };
      }
    }
  } catch (_) {}
  return { ...DEFAULTS };
}

function saveConfig(cfg) {
  fs.mkdirSync(configHome, { recursive: true });
  fs.writeFileSync(configPath, JSON.stringify(cfg, null, 2) + "\n", "utf-8");

  let payload = { version: 2, servers: [] };
  try {
    if (fs.existsSync(serversPath)) {
      const parsed = JSON.parse(fs.readFileSync(serversPath, "utf-8"));
      if (parsed && Array.isArray(parsed.servers)) payload = parsed;
    }
  } catch (_) {}

  const wsValid = cfg.workspace && fs.existsSync(cfg.workspace) ? path.resolve(cfg.workspace) : "";
  let updated = false;
  for (const srv of payload.servers) {
    if (srv && (srv.is_default || srv.server_type === "noderust")) {
      srv.host = cfg.host;
      srv.port = cfg.port;
      if (wsValid) srv.workspace = wsValid;
      srv.is_default = true;
      updated = true;
      break;
    }
  }
  if (!updated) {
    payload.servers.unshift({
      id: "default",
      name: "Node Rust",
      host: cfg.host,
      port: cfg.port,
      workspace: wsValid || process.cwd(),
      is_default: true,
      server_type: "noderust",
      start_command: "",
      logo_path: "",
    });
  }
  payload.version = 2;
  fs.writeFileSync(serversPath, JSON.stringify(payload, null, 2) + "\n", "utf-8");
}

function parseYesNo(raw, fallback) {
  const s = String(raw || "").trim().toLowerCase();
  if (!s) return fallback;
  if (["y", "yes", "ya", "1", "true"].includes(s)) return true;
  if (["n", "no", "tidak", "0", "false"].includes(s)) return false;
  return fallback;
}

function createLineReader() {
  if (process.stdin.isTTY) {
    const rl = readline.createInterface({ input: process.stdin, output: process.stdout });
    return {
      ask: (prompt) => new Promise((resolve) => rl.question(prompt, resolve)),
      close: () => rl.close(),
    };
  }
  let lines = [];
  try {
    lines = fs.readFileSync(0, "utf-8").split(/\r?\n/);
  } catch (_) {}
  let idx = 0;
  return {
    ask: async (prompt) => {
      process.stdout.write(prompt);
      const ans = idx < lines.length ? lines[idx++] : "";
      process.stdout.write("\n");
      return ans;
    },
    close: () => {},
  };
}

async function runInteractiveSetup() {
  const cur = loadExistingConfig();
  const reader = createLineReader();
  try {
    console.log("\n=== Node Rust (@noderust/cli) Setup ===");
    console.log("Tekan Enter jika ingin menggunakan nilai default.\n");

    let port = cur.port;
    while (true) {
      const rawPort = (await reader.ask(`Studio Port [${cur.port}]: `)).trim();
      if (!rawPort) {
        port = cur.port;
        break;
      }
      const num = Number(rawPort);
      if (Number.isInteger(num) && num >= 1 && num <= 65535) {
        port = num;
        break;
      }
      console.log("  Port tidak valid. Masukkan angka 1 - 65535.");
    }

    const host = (await reader.ask(`Bind Host [${cur.host}]: `)).trim() || cur.host;
    const default_export_format =
      (await reader.ask(`Default export format [${cur.default_export_format}]: `))
        .trim()
        .replace(/^\./, "")
        .toLowerCase() || cur.default_export_format;
    const wsLabel = cur.workspace || "folder aktif saat dijalankan";
    const rawWs = (await reader.ask(`Default workspace directory [${wsLabel}]: `)).trim();
    const workspace = rawWs || cur.workspace;

    const cfg = { host, port, default_export_format, workspace };
    saveConfig(cfg);
    console.log(`\n[@noderust/cli] Konfigurasi tersimpan di ${configPath}`);
    console.log(`[@noderust/cli] Studio default: http://${cfg.host}:${cfg.port}`);

    const installHook = parseYesNo(
      await reader.ask("Install smart `node` shell wrapper sekarang? [Y/n]: "),
      true
    );
    if (installHook && !process.env.NODERUST_HOME) {
      const exeName = process.platform === "win32" ? "node-rust.exe" : "node-rust";
      const bin = [
        path.join(nativeDir, exeName),
        path.join(pkgRoot, "target", "release", exeName),
      ].find((p) => fs.existsSync(p));
      if (bin) {
        spawnSync(bin, ["install-shell"], { stdio: "inherit" });
      }
    }
  } finally {
    reader.close();
  }
}

async function maybeDownloadBinary() {
  if (process.env.NODERUST_SKIP_DOWNLOAD === "1") return;
  const exeName = process.platform === "win32" ? "node-rust.exe" : "node-rust";
  if (
    fs.existsSync(path.join(nativeDir, exeName)) ||
    fs.existsSync(path.join(pkgRoot, "target", "release", exeName))
  ) {
    return;
  }

  const asset = platformAsset();
  if (!asset) {
    console.warn(
      `[@noderust/cli] No prebuilt binary for ${process.platform}/${process.arch}. Build from source with Cargo.`
    );
    return;
  }

  const url = `https://github.com/Reyofficial77/noderust/releases/download/v${pkg.version}/${asset}`;
  const tmpFile = path.join(os.tmpdir(), `noderust-${process.pid}-${asset}`);
  try {
    console.log(`[@noderust/cli] Downloading ${asset}...`);
    await downloadFile(url, tmpFile);
    extractArchive(tmpFile, nativeDir);
  } catch (err) {
    console.warn(
      `[@noderust/cli] Could not download prebuilt binary (${err.message}).\n` +
        "You can build locally with `cargo build --release --workspace` or set NODERUST_BIN."
    );
  } finally {
    try {
      if (fs.existsSync(tmpFile)) fs.unlinkSync(tmpFile);
    } catch (_) {}
  }
}

async function main() {
  await maybeDownloadBinary();

  const forceInteractive = process.argv.includes("--interactive");
  const isInteractive =
    forceInteractive ||
    (!process.env.CI &&
      process.env.NODERUST_NONINTERACTIVE !== "1" &&
      Boolean(process.stdin.isTTY) &&
      Boolean(process.stdout.isTTY));

  if (isInteractive) {
    await runInteractiveSetup();
    return;
  }

  if (!fs.existsSync(configPath)) {
    saveConfig(DEFAULTS);
  }
  console.log(
    `[@noderust/cli] Ready with default Studio port ${DEFAULTS.port} (${configPath}).\n` +
      "  Tip: run `node-rust setup` (or reinstall with `--foreground-scripts`) to customize port & settings.\n" +
      "  Tip: run `node src-cli` for the interactive terminal SRC panel."
  );
}

main();

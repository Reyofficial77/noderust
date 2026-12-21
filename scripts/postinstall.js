"use strict";

const fs = require("fs");
const path = require("path");
const readline = require("readline");
const { spawnSync } = require("child_process");
const {
  defaultNativeDir,
  ensureNativeBinaries,
  getConfigHome,
  getFallbackBinDir,
} = require("../bin/download-binary");

const pkgRoot = path.resolve(__dirname, "..");
const configHome = getConfigHome();
const configPath = path.join(configHome, "config.json");
const serversPath = path.join(configHome, "servers.json");

const BANNER = [
  "███╗   ██╗ ██████╗ ██████╗ ███████╗██████╗ ██╗   ██╗███████╗████████╗",
  "████╗  ██║██╔═══██╗██╔══██╗██╔════╝██╔══██╗██║   ██║██╔════╝╚══██╔══╝",
  "██╔██╗ ██║██║   ██║██║  ██║█████╗  ██████╔╝██║   ██║███████╗   ██║   ",
  "██║╚██╗██║██║   ██║██║  ██║██╔══╝  ██╔══██╗██║   ██║╚════██║   ██║   ",
  "██║ ╚████║╚██████╔╝██████╔╝███████╗██║  ██║╚██████╔╝███████║   ██║   ",
  "╚═╝  ╚═══╝ ╚═════╝ ╚═════╝ ╚══════╝╚═╝  ╚═╝ ╚═════╝ ╚══════╝   ╚═╝   ",
  "                   [ // NPM SETUP // v0.1.1 // ]                     ",
];

const HOSTS = ["127.0.0.1", "0.0.0.0"];
const FORMATS = ["nodest", "glb", "gltf", "obj", "stl", "ply", "off"];

const orange = (s, c) => (c ? `\x1b[1;38;5;208m${s}\x1b[0m` : s);
const deepOrange = (s, c) => (c ? `\x1b[38;5;202m${s}\x1b[0m` : s);
const amber = (s, c) => (c ? `\x1b[38;5;214m${s}\x1b[0m` : s);
const dim = (s, c) => (c ? `\x1b[38;5;245m${s}\x1b[0m` : s);
const selected = (s, c) => (c ? `\x1b[1;38;5;16;48;5;208m${s}\x1b[0m` : s);

const DEFAULTS = {
  host: "127.0.0.1",
  port: 7070,
  default_export_format: "nodest",
  workspace: "",
};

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

function findInstalledCli() {
  const exeName = process.platform === "win32" ? "node-rust.exe" : "node-rust";
  const candidates = [
    path.join(defaultNativeDir, exeName),
    path.join(getFallbackBinDir(), exeName),
    path.join(pkgRoot, "target", "release", exeName),
  ];
  return candidates.find((p) => fs.existsSync(p)) || null;
}

function readKeyTTY() {
  return new Promise((resolve) => {
    const onData = (buf) => {
      cleanup();
      const s = buf.toString("utf-8");
      if (s === "\x1b[A") return resolve("UP");
      if (s === "\x1b[B") return resolve("DOWN");
      if (s === "\x1b[C") return resolve("RIGHT");
      if (s === "\x1b[D") return resolve("LEFT");
      if (s === "\r" || s === "\n") return resolve("ENTER");
      if (s === "\x03") return resolve("CTRL_C");
      if (s === "\x1b") return resolve("ESC");
      if (s === "\t") return resolve("DOWN");
      resolve(s.toLowerCase());
    };
    const cleanup = () => {
      process.stdin.removeListener("data", onData);
      try {
        process.stdin.setRawMode(false);
      } catch (_) {}
      process.stdin.pause();
    };
    try {
      process.stdin.setRawMode(true);
    } catch (_) {}
    process.stdin.resume();
    process.stdin.once("data", onData);
  });
}

function askLineTTY(prompt) {
  const rl = readline.createInterface({ input: process.stdin, output: process.stdout });
  return new Promise((resolve) =>
    rl.question(prompt, (ans) => {
      rl.close();
      resolve(ans);
    })
  );
}

async function runArrowMenuTTY() {
  const useColor = Boolean(process.stdout.isTTY);
  let cfg = loadExistingConfig();
  let installHook = true;
  let cursor = 0;
  let notice = "";
  let done = false;
  let saved = false;

  const rows = () => [
    ["Studio Port", String(cfg.port)],
    ["Bind Host", cfg.host],
    ["Default Export Format", cfg.default_export_format.toUpperCase()],
    ["Default Workspace", cfg.workspace || "(active directory)"],
    ["Install 'node' Wrapper", installHook ? "YES" : "NO"],
    ["[ Save & Apply ]", ""],
    ["[ Reset Defaults ]", ""],
    ["[ Cancel / Exit ]", ""],
  ];

  const render = () => {
    const list = rows();
    const border = deepOrange("+" + "-".repeat(69) + "+", useColor);
    const out = BANNER.map((l, i) => (i < 3 ? orange(l, useColor) : i < 6 ? deepOrange(l, useColor) : amber(l, useColor)));
    out.push(border);
    list.forEach(([label, val], idx) => {
      const sel = idx === cursor;
      const body = `${sel ? ">> " : "   "}${val ? label.padEnd(28) + " : " + val : label}`.padEnd(67);
      const styled = sel ? selected(body, useColor) : idx === 5 ? amber(body, useColor) : body;
      out.push(deepOrange("| ", useColor) + styled + deepOrange(" |", useColor));
      if (idx === 4) out.push(border);
    });
    out.push(border);
    if (notice) out.push(amber(`  > ${notice}`, useColor));
    out.push(dim("  Up/Down: Move  |  Left/Right: Change  |  Enter: Select/Edit  |  Q: Exit", useColor));
    process.stdout.write("\x1b[2J\x1b[H" + out.join("\n") + "\n");
  };

  process.stdout.write("\x1b[?25l");
  try {
    while (!done) {
      render();
      const key = await readKeyTTY();
      if (key === "q" || key === "ESC" || key === "CTRL_C") done = true;
      else if (key === "UP") cursor = (cursor - 1 + 8) % 8;
      else if (key === "DOWN") cursor = (cursor + 1) % 8;
      else if (key === "LEFT" || key === "RIGHT") {
        const step = key === "LEFT" ? -1 : 1;
        if (cursor === 0) cfg.port = Math.max(1, Math.min(65535, cfg.port + step));
        else if (cursor === 1) cfg.host = HOSTS[(Math.max(0, HOSTS.indexOf(cfg.host)) + step + HOSTS.length) % HOSTS.length];
        else if (cursor === 2) cfg.default_export_format = FORMATS[(Math.max(0, FORMATS.indexOf(cfg.default_export_format)) + step + FORMATS.length) % FORMATS.length];
        else if (cursor === 4) installHook = !installHook;
      } else if (key === "ENTER") {
        if (cursor === 0) {
          process.stdout.write("\x1b[?25h\n");
          const raw = (await askLineTTY(`Studio Port [${cfg.port}]: `)).trim();
          process.stdout.write("\x1b[?25l");
          if (raw) {
            const n = Number(raw);
            if (Number.isInteger(n) && n >= 1 && n <= 65535) {
              cfg.port = n;
              notice = `Port updated to ${n}`;
            } else notice = "Invalid port (must be 1-65535)";
          }
        } else if (cursor === 1) {
          process.stdout.write("\x1b[?25h\n");
          const raw = (await askLineTTY(`Bind Host [${cfg.host}]: `)).trim();
          process.stdout.write("\x1b[?25l");
          if (raw) cfg.host = raw;
        } else if (cursor === 2) {
          cfg.default_export_format = FORMATS[(Math.max(0, FORMATS.indexOf(cfg.default_export_format)) + 1) % FORMATS.length];
        } else if (cursor === 3) {
          process.stdout.write("\x1b[?25h\n");
          const raw = (await askLineTTY(`Default Workspace [${cfg.workspace || "active dir"}]: `)).trim();
          process.stdout.write("\x1b[?25l");
          cfg.workspace = raw;
        } else if (cursor === 4) {
          installHook = !installHook;
        } else if (cursor === 5) {
          saved = true;
          done = true;
        } else if (cursor === 6) {
          cfg = { ...DEFAULTS };
          installHook = true;
          notice = `Reset to defaults (port ${DEFAULTS.port})`;
        } else if (cursor === 7) {
          done = true;
        }
      }
    }
  } finally {
    process.stdout.write("\x1b[?25h\n");
  }

  if (!saved) {
    console.log("[@noderust/cli] Setup cancelled. Existing configuration unchanged.");
    return;
  }
  saveConfig(cfg);
  console.log(amber(`[@noderust/cli] Saved config : ${configPath}`, useColor));
  console.log(amber(`[@noderust/cli] Studio URL   : http://${cfg.host}:${cfg.port}`, useColor));
  if (installHook && !process.env.NODERUST_HOME) {
    const bin = findInstalledCli();
    if (bin) spawnSync(bin, ["install-shell"], { stdio: "inherit" });
  }
}

async function runPipedSetup() {
  const cur = loadExistingConfig();
  let lines = [];
  try {
    lines = fs.readFileSync(0, "utf-8").split(/\r?\n/);
  } catch (_) {}
  let idx = 0;
  const ask = (prompt) => {
    process.stdout.write(prompt + "\n");
    return idx < lines.length ? lines[idx++] : "";
  };

  BANNER.forEach((l) => console.log(l));
  console.log("Press Enter to keep default values.\n");

  let port = cur.port;
  while (true) {
    const rawPort = ask(`Studio Port [${cur.port}]: `).trim();
    if (!rawPort) break;
    const num = Number(rawPort);
    if (Number.isInteger(num) && num >= 1 && num <= 65535) {
      port = num;
      break;
    }
    console.log("  Invalid port. Enter a number between 1 and 65535.");
  }
  const host = ask(`Bind Host [${cur.host}]: `).trim() || cur.host;
  const default_export_format = ask(`Default export format [${cur.default_export_format}]: `).trim().replace(/^\./, "").toLowerCase() || cur.default_export_format;
  const workspace = ask(`Default workspace [${cur.workspace || "active dir"}]: `).trim() || cur.workspace;

  const cfg = { host, port, default_export_format, workspace };
  saveConfig(cfg);
  console.log(`\n[@noderust/cli] Saved config to ${configPath}`);
  console.log(`[@noderust/cli] Default Studio: http://${cfg.host}:${cfg.port}`);

  const installHook = parseYesNo(ask("Install smart `node` shell wrapper now? [Y/n]: "), true);
  if (installHook && !process.env.NODERUST_HOME) {
    const bin = findInstalledCli();
    if (bin) spawnSync(bin, ["install-shell"], { stdio: "inherit" });
  }
}

async function maybeDownloadBinary() {
  if (process.env.NODERUST_SKIP_DOWNLOAD === "1") return;
  if (findInstalledCli()) return;
  try {
    await ensureNativeBinaries({ quiet: false });
  } catch (err) {
    console.warn(
      `[@noderust/cli] Could not download prebuilt binary (${err.message}).\n` +
        "It will retry automatically on first run, or you can build locally with `cargo build --release --workspace`."
    );
  }
}

async function main() {
  await maybeDownloadBinary();

  const forceInteractive = process.argv.includes("--interactive");
  const isTTY = Boolean(process.stdin.isTTY) && Boolean(process.stdout.isTTY);
  if (isTTY && !process.env.CI && process.env.NODERUST_NONINTERACTIVE !== "1") {
    await runArrowMenuTTY();
    return;
  }
  if (forceInteractive) {
    await runPipedSetup();
    return;
  }

  if (!fs.existsSync(configPath)) {
    saveConfig(DEFAULTS);
  }
  console.log(
    `[@noderust/cli] Ready with default Studio port ${DEFAULTS.port} (${configPath}).\n` +
      "  Tip: run `node-rust setup` (or reinstall with `--allow-scripts=@noderust/cli --foreground-scripts`) for the interactive orange setup menu.\n" +
      "  Tip: run `node src-cli` for the interactive terminal SRC panel."
  );
}

main();

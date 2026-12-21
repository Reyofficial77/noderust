#!/usr/bin/env node
"use strict";

const { runBinary } = require("./resolve-binary");

runBinary("node-rust-src", "NODERUST_SRC_BIN", process.argv.slice(2)).catch((err) => {
  console.error(`Error: ${err && err.message ? err.message : err}`);
  process.exit(1);
});

#!/usr/bin/env node
"use strict";

const { runBinary } = require("./resolve-binary");
runBinary("node-rust", "NODERUST_BIN", process.argv.slice(2));

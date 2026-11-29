// Build one channel with the same front end and Tauri configuration.
//
// The channel has to reach Vite before `beforeBuildCommand` runs, because the
// front end bakes it into the bundle. Setting the variable here, around the
// whole Tauri process, is what makes that true for every platform and for the
// nested `pnpm build` that Tauri starts itself.
//
// Usage:
//   node scripts/build-channel.mjs direct
//   node scripts/build-channel.mjs microsoft-store --target x86_64-pc-windows-msvc \
//        --config src-tauri/tauri.windows.store.conf.json
//   node scripts/build-channel.mjs mas

import { spawn } from "node:child_process";

const CHANNELS = new Set(["direct", "mas", "microsoft-store"]);

// `pnpm run <script> -- --flag` leaves a literal `--` in argv; it is a separator,
// not a Tauri argument.
const argv = process.argv.slice(2).filter((argument) => argument !== "--");
const [channel, ...args] = argv;

if (!CHANNELS.has(channel)) {
  console.error(
    `unknown channel: ${channel ?? "(none)"}; expected one of ${[...CHANNELS].join(", ")}`
  );
  process.exit(64);
}

const command = process.platform === "win32" ? "pnpm.cmd" : "pnpm";
const child = spawn(command, ["exec", "tauri", "build", ...args], {
  stdio: "inherit",
  env: {
    ...process.env,
    VITE_APP_CHANNEL: channel
  },
  // A `.cmd` shim cannot be started by CreateProcess without a shell on Windows.
  shell: process.platform === "win32"
});

child.on("error", (error) => {
  console.error(`could not start tauri: ${error.message}`);
  process.exit(1);
});

child.on("exit", (code, signal) => {
  if (signal) {
    console.error(`tauri exited on signal ${signal}`);
    process.exit(1);
  }
  process.exit(code ?? 1);
});

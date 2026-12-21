#!/usr/bin/env node
// Builds the Worktree Cleaner CLI and places it where Tauri expects a sidecar.
//
// Tauri resolves `bundle.externalBin` entries as `<path>-<TARGET_TRIPLE>`, so the
// file staged here is `src-tauri/binaries/wtc-<triple>` (`.exe` on Windows).
// `--profile debug` is used by dev runs and the Rust lint gate; `--profile
// release` is used by `tauri build`.
//
// When Tauri builds a universal macOS app it compiles each architecture
// separately and looks up both the per-architecture sidecar and the
// `universal-apple-darwin` sidecar that the bundler copies into the app, so
// the thin binaries are staged and merged with `lipo` under that name.
//
// Usage:
//   node scripts/stage-cli.mjs --profile debug
//   node scripts/stage-cli.mjs --profile release
//
// Tauri sets TAURI_ENV_TARGET_TRIPLE for its beforeDevCommand/beforeBuildCommand
// hooks. A direct invocation falls back to the host triple.

import { execFileSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

function option(name) {
  const index = process.argv.indexOf(name);
  if (index === -1) return null;
  const value = process.argv[index + 1];
  if (!value || value.startsWith("--")) {
    throw new Error(`${name} needs a value`);
  }
  return value;
}

function hostTriple() {
  const output = execFileSync("rustc", ["-vV"], { encoding: "utf8" });
  const match = output.match(/^host:\s*(\S+)$/m);
  if (!match) throw new Error("could not determine the host triple from rustc -vV");
  return match[1];
}

function main() {
  const profile = option("--profile") ?? "debug";
  if (profile !== "debug" && profile !== "release") {
    throw new Error(`unknown profile: ${profile}; expected debug or release`);
  }
  const requested = (process.env.TAURI_ENV_TARGET_TRIPLE ?? "").trim() || hostTriple();
  const targets =
    requested === "universal-apple-darwin"
      ? ["aarch64-apple-darwin", "x86_64-apple-darwin"]
      : [requested];
  const extension = requested.includes("windows") ? ".exe" : "";
  const outDir = join(root, "src-tauri", "binaries");
  mkdirSync(outDir, { recursive: true });

  for (const triple of targets) {
    const cargoArgs = [
      "build",
      "--locked",
      "-p",
      "worktree-cli",
      "--bin",
      "wtc",
      "--target",
      triple
    ];
    if (profile === "release") cargoArgs.push("--release");
    execFileSync("cargo", cargoArgs, { cwd: root, stdio: "inherit" });

    const built = join(root, "target", triple, profile, `wtc${extension}`);
    if (!existsSync(built)) {
      throw new Error(`cargo did not produce ${built}`);
    }
    const destination = join(outDir, `wtc-${triple}${extension}`);
    copyFileSync(built, destination);
    if (!triple.includes("windows")) chmodSync(destination, 0o755);
    console.log(`staged ${destination}`);
  }

  if (requested === "universal-apple-darwin") {
    const destination = join(outDir, `wtc-${requested}`);
    const inputs = targets.map((triple) => join(outDir, `wtc-${triple}`));
    execFileSync("lipo", ["-create", ...inputs, "-output", destination], {
      cwd: root,
      stdio: "inherit"
    });
    chmodSync(destination, 0o755);
    console.log(`staged ${destination}`);
  }
}

try {
  main();
} catch (error) {
  console.error(`stage-cli: ${error instanceof Error ? error.message : String(error)}`);
  process.exit(1);
}

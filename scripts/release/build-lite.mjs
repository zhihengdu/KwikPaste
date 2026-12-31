// Build the two native targets of this host. Never upload files or change Git refs.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { ROOT, targetInfo, workspaceVersion } from "./package-native.mjs";

const { values } = parseArgs({ options: { out: { type: "string" } } });
const windows = process.platform === "win32";
if ((!windows && process.platform !== "darwin") || process.env.GITHUB_ACTIONS) {
  throw new Error("Build Lite locally on Windows or macOS");
}
const version = workspaceVersion();
const out = resolve(values.out ?? join(ROOT, "dist", `lite-v${version}`));
if (existsSync(out) && readdirSync(out).length > 0) {
  throw new Error(
    `Refusing to overwrite ${out}; choose an empty --out directory`,
  );
}

const git = (...args) => {
  return execFileSync("git", args, { cwd: ROOT, encoding: "utf8" }).trim();
};
const sha = git("rev-parse", "HEAD");
if (
  git(
    "status",
    "--porcelain",
    "--",
    ".",
    ":(exclude)docs/",
    ":(exclude)README.md",
  )
) {
  throw new Error("Commit source changes before building Lite");
}

// sqlx stores the hash of the bytes on disk. A checkout from the other OS breaks upgrades.
const eol = windows ? "w/crlf" : "w/lf";
for (const row of git(
  "ls-files",
  "--eol",
  "--",
  "crates/kwikpaste-core/migrations/*.sql",
).split("\n")) {
  if (row.split(/\s+/)[1] !== eol) {
    throw new Error(`Expected ${eol} for migrations in this checkout: ${row}`);
  }
}

// package-native reads target/<triple>/release; never package a stale executable from another target dir.
const env = {
  ...process.env,
  CARGO_TARGET_DIR: join(ROOT, "target"),
  CI: "true",
};
if (windows) {
  env.CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS =
    "-C target-feature=+crt-static";
  env.CARGO_TARGET_AARCH64_PC_WINDOWS_MSVC_RUSTFLAGS =
    "-C target-feature=+crt-static";
} else {
  env.MACOSX_DEPLOYMENT_TARGET = "10.15";
  env.APPLE_SIGNING_IDENTITY = "-";
}
const run = (command, ...args) => {
  execFileSync(command, args, { cwd: ROOT, env, stdio: "inherit" });
};
for (const check of ["migration-parity", "release-config", "release-guards"]) {
  run(process.execPath, `scripts/ci/check-${check}.mjs`);
}

const targets = windows
  ? ["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"]
  : ["aarch64-apple-darwin", "x86_64-apple-darwin"];
for (const target of targets) {
  const flags = ["--target", target, "--features", "production-identity"];
  run(
    "cargo",
    "build",
    "--locked",
    "--release",
    "-p",
    "kwikpaste-app",
    ...flags,
  );
  const exe = join(
    "target",
    target,
    "release",
    windows ? "KwikPaste.exe" : "KwikPaste",
  );
  if (windows) {
    run(
      process.execPath,
      "scripts/ci/check-pe.mjs",
      exe,
      "--version",
      version,
      "--production",
    );
  }
  run(
    process.execPath,
    "scripts/release/package-native.mjs",
    ...flags,
    "--out",
    out,
    "--no-sign",
  );
  run(
    process.execPath,
    "scripts/ci/check-native-artifacts.mjs",
    out,
    "--version",
    version,
    "--unsigned",
    "--exe",
    exe,
  );
  if (!windows) {
    run(
      "hdiutil",
      "verify",
      join(out, `KwikPaste_${version}_${targetInfo(target).arch}.dmg`),
    );
  }
}
process.stdout.write(`Built Lite ${version} at ${sha}\n${out}\n`);

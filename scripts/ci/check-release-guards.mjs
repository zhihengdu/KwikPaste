// Lite builds locally. The two upstream-only channel workflows must keep 1.x and 2.x separate.
// Run the actual guard snippets in bash, without pushing tags or publishing assets.
// Usage: node scripts/ci/check-release-guards.mjs
import { spawnSync } from "node:child_process";
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "..", "..");
const WORKFLOWS = join(ROOT, ".github", "workflows");
const failures = [];

const say = (line) => {
  process.stdout.write(`${line}\n`);
};

const check = (ok, label) => {
  if (ok) {
    say(`ok   ${label}`);
  } else {
    failures.push(label);
    say(`FAIL ${label}`);
  }
};

const workflow = (name) => {
  return readFileSync(join(WORKFLOWS, name), "utf8").replaceAll("\r\n", "\n");
};

/**
 * The lines between `# >>> name` and `# <<< name`, dedented.
 */
const snippet = (text, name) => {
  const lines = text.split("\n");
  const start = lines.findIndex((line) => line.trim() === `# >>> ${name}`);
  const end = lines.findIndex((line) => line.trim() === `# <<< ${name}`);
  if (start < 0 || end < start) {
    throw new Error(`no ${name} snippet`);
  }
  const indent = lines[start].match(/^ */)[0].length;

  return lines
    .slice(start + 1, end)
    .map((line) => line.slice(indent))
    .join("\n");
};

const bash = () => {
  const git = "C:\\Program Files\\Git\\bin\\bash.exe";
  // On Windows a bare `bash` may be WSL's launcher; Git's bash is what GitHub's `shell: bash` uses.
  return process.platform === "win32" && existsSync(git) ? git : "bash";
};

/**
 * Runs a snippet with bash in a scratch directory; returns `{ status, output }` where output is what it
 * wrote to $GITHUB_OUTPUT.
 */
const runSnippet = (code, variables, files = {}) => {
  const dir = mkdtempSync(join(tmpdir(), "release-guard-"));
  try {
    for (const [name, content] of Object.entries(files)) {
      writeFileSync(join(dir, name), content);
    }
    const prelude = Object.entries(variables)
      .map(([name, value]) => `${name}=${JSON.stringify(value)}`)
      .join("\n");
    const script = `set -euo pipefail\nGITHUB_OUTPUT=github-output.txt\n: > "$GITHUB_OUTPUT"\n${prelude}\n${code}\n`;
    writeFileSync(join(dir, "snippet.sh"), script);
    const result = spawnSync(bash(), ["snippet.sh"], {
      cwd: dir,
      encoding: "utf8",
    });
    if (result.error) {
      throw result.error;
    }

    return {
      output: readFileSync(join(dir, "github-output.txt"), "utf8"),
      status: result.status,
    };
  } finally {
    rmSync(dir, { force: true, recursive: true });
  }
};

const ONE_X = [
  "v1.4.0",
  "v1.4.1",
  "v1.4.1-beta.1",
  "v1.10.0",
  "v1.4.2-nightly.20270101.1",
];
const TWO_PLUS = [
  "v2.0.0",
  "v2.0.0-beta.1",
  "v2.1.3",
  "v2.0.0-rc.2",
  "v3.0.0",
  "v9.9.9",
  "v10.0.0",
  "v12.0.0-rc.1",
];

// Automatic builds must not return when syncing workflow files from upstream.
for (const name of [
  "native-ci",
  "native-release",
  "native-install-over-1x",
  "release",
  "nightly",
]) {
  check(
    !existsSync(join(WORKFLOWS, `${name}.yml`)) &&
      !existsSync(join(WORKFLOWS, `${name}.yaml`)),
    `${name} is not an active workflow`,
  );
}

const pointerGuard = snippet(workflow("channel-pointer.yml"), "v2-guard");
for (const tag of [...ONE_X, "channel-beta", "channel-v2-stable"]) {
  const result = runSnippet(pointerGuard, { tag_name: tag });
  check(
    result.status === 0 && result.output === "",
    `channel-pointer.yml handles ${tag} as before`,
  );
}
for (const tag of TWO_PLUS) {
  const result = runSnippet(pointerGuard, { tag_name: tag });
  check(
    result.status === 0 && result.output.includes("proceed=false"),
    `channel-pointer.yml skips ${tag}`,
  );
}

const pointerV2 = workflow("channel-pointer-v2.yml");
for (const [name, text] of [
  ["channel-pointer.yml", workflow("channel-pointer.yml")],
  ["channel-pointer-v2.yml", pointerV2],
]) {
  check(
    /^ {4}if: github\.repository == 'ManSanDADADA\/KwikPaste'$/m.test(text),
    `${name} restricts external publishing to the upstream repository`,
  );
}
const names =
  "KwikPaste_2.0.0_x64-setup.exe\nKwikPaste_2.0.0_x64-setup.exe.sig\nlatest-v2.json\n";
const guard = snippet(pointerV2, "no-latest-json");
for (const latest of [false, true]) {
  const result = runSnippet(
    guard,
    { TAG_NAME: "v2.0.0", tag_name: "v2.0.0" },
    { "asset-names.txt": latest ? `${names}latest.json\n` : names },
  );
  check(
    latest ? result.status !== 0 : result.status === 0,
    latest
      ? "channel-pointer-v2.yml stops on a latest.json asset"
      : "channel-pointer-v2.yml accepts a 2.x release with latest-v2.json",
  );
}

const v1Skip = snippet(pointerV2, "v1-skip");
for (const tag of [...ONE_X, "channel-v2-stable", "channel-beta"]) {
  check(
    runSnippet(v1Skip, { tag_name: tag }).output.includes("proceed=false"),
    `channel-pointer-v2.yml skips ${tag}`,
  );
}
for (const tag of TWO_PLUS) {
  const result = runSnippet(v1Skip, { tag_name: tag });
  check(
    result.status === 0 && result.output === "",
    `channel-pointer-v2.yml publishes ${tag}`,
  );
}

if (failures.length > 0) {
  say(`${failures.length} check(s) failed.`);
  process.exit(1);
}
say("The 1.x channels never see 2.x, and 2.x never publishes latest.json.");

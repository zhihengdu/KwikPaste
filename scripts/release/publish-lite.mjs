// Fork 安装包发布：不接入上游更新源，不生成更新签名，CI 和包齐全后才建立不可移动的标签。
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { workspaceVersion } from "./package-native.mjs";

const repository = "zhihengdu/KwikPaste";
const sha = process.env.GITHUB_SHA;
if (
  process.env.GITHUB_REPOSITORY !== repository ||
  !/^[0-9a-f]{40}$/.test(sha ?? "")
) {
  throw new Error(
    "Lite publishing requires the approved repository and an exact commit SHA",
  );
}

/** Runs gh without shell interpolation; errors retain the command's failure status. */
const gh = (...args) => {
  return execFileSync("gh", args, { encoding: "utf8" }).trim();
};

const runs = JSON.parse(
  gh(
    "run",
    "list",
    "--repo",
    repository,
    "--workflow",
    "native-ci.yml",
    "--commit",
    sha,
    "--limit",
    "30",
    "--json",
    "headSha,headBranch,status,conclusion,url",
  ),
);
if (
  !runs.some((run) => {
    return (
      run.headSha === sha &&
      run.headBranch === "main" &&
      run.status === "completed" &&
      run.conclusion === "success"
    );
  })
) {
  throw new Error("The exact commit has no successful Native CI on main");
}
if (process.argv.includes("--check-ci")) {
  process.stdout.write(`Native CI passed for ${sha}\n`);
  process.exit(0);
}

const dirIndex = process.argv.indexOf("--dir");
const directory = process.argv[dirIndex + 1];
if (dirIndex < 0 || !directory) {
  throw new Error("--dir is required");
}
const version = workspaceVersion();
const tag = `lite-v${version}`;
const expected = [
  `KwikPaste_${version}_x64-setup.exe`,
  `KwikPaste_${version}_arm64-setup.exe`,
  `KwikPaste_${version}_x64_portable.zip`,
  `KwikPaste_${version}_arm64_portable.zip`,
  `KwikPaste_${version}_aarch64.dmg`,
  `KwikPaste_${version}_x64.dmg`,
  `KwikPaste_${version}_aarch64.app.tar.gz`,
  `KwikPaste_${version}_x64.app.tar.gz`,
].sort();
const files = readdirSync(directory)
  .filter((name) => {
    return name !== "SHA256SUMS.txt";
  })
  .sort();
if (JSON.stringify(files) !== JSON.stringify(expected)) {
  throw new Error(
    `Package set differs from the eight required assets: ${files.join(", ")}`,
  );
}
const checksums = files
  .map((name) => {
    const bytes = readFileSync(join(directory, name));
    if (bytes.length < 1024 * 1024) {
      throw new Error(`${name} is unexpectedly small`);
    }
    return `${createHash("sha256").update(bytes).digest("hex")}  ${name}\n`;
  })
  .join("");
writeFileSync(join(directory, "SHA256SUMS.txt"), checksums);
const branch = JSON.parse(gh("api", `repos/${repository}/git/ref/heads/main`));
if (branch.object.sha !== sha) {
  throw new Error(
    "main advanced after this release build; re-run CI and release for the new SHA",
  );
}

const releases = JSON.parse(
  gh("api", `repos/${repository}/releases?per_page=100`),
);
const existing = releases.find((release) => {
  return release.tag_name === tag;
});
if (existing && !existing.draft) {
  throw new Error("Refusing to overwrite a published release");
}
const refs = JSON.parse(
  gh("api", `repos/${repository}/git/matching-refs/tags/${tag}`),
);
const ref = refs.find((entry) => {
  return entry.ref === `refs/tags/${tag}`;
});
if (ref) {
  const target =
    ref.object.type === "tag"
      ? JSON.parse(gh("api", `repos/${repository}/git/tags/${ref.object.sha}`))
          .object.sha
      : ref.object.sha;
  if (target !== sha) {
    throw new Error(
      "Existing tag points at another commit; tags are never moved",
    );
  }
} else {
  gh(
    "api",
    `repos/${repository}/git/refs`,
    "--method",
    "POST",
    "-f",
    `ref=refs/tags/${tag}`,
    "-f",
    `sha=${sha}`,
  );
}
if (!existing) {
  gh(
    "release",
    "create",
    tag,
    "--repo",
    repository,
    "--verify-tag",
    "--draft",
    "--title",
    `KwikPaste Lite v${version}｜性能优化与无 GPU 兼容增强`,
    "--notes-file",
    `docs/RELEASE_${version}.zh-CN.md`,
  );
}
gh(
  "release",
  "upload",
  tag,
  "--repo",
  repository,
  "--clobber",
  ...[...files, "SHA256SUMS.txt"].map((name) => {
    return join(directory, name);
  }),
);
process.stdout.write(
  `Draft ${tag} is complete at ${sha}; verify downloads before publishing.\n`,
);

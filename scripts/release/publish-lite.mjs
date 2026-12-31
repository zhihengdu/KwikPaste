// Local verification by default. Only --draft contacts GitHub; publication stays manual.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { checkDirectory } from "../ci/check-native-artifacts.mjs";
import { ROOT, workspaceVersion } from "./package-native.mjs";

const repository = "zhihengdu/KwikPaste";
const { values } = parseArgs({
  options: {
    dir: { type: "string" },
    draft: { type: "boolean" },
    sha: { type: "string" },
  },
});
const { sha } = values;
if (
  values.draft &&
  (process.env.GITHUB_ACTIONS || !/^[0-9a-f]{40}$/.test(sha ?? ""))
) {
  throw new Error("Use --draft locally with --sha <full build commit>");
}
const version = workspaceVersion();
if (!/^2\.\d+\.\d+$/.test(version)) {
  throw new Error("Expected a stable 2.x workspace version");
}
const tag = `lite-v${version}`;
const directory = resolve(values.dir ?? join(ROOT, "dist", tag));
const sums = "SHA256SUMS.txt";
const title = `KwikPaste Lite v${version}`;
const notes = join(ROOT, "docs", `RELEASE_${version}.zh-CN.md`);
const body = readFileSync(notes, "utf8");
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

const sha256 = (bytes) => {
  return createHash("sha256").update(bytes).digest("hex");
};

/** Check the packages, then generate missing checksums or verify the existing file unchanged. */
const verifyLocal = () => {
  const files = readdirSync(directory, { withFileTypes: true });
  for (const file of files) {
    if (
      !file.isFile() ||
      (file.name !== sums && !expected.includes(file.name))
    ) {
      throw new Error(`Unexpected entry: ${file.name}`);
    }
  }
  const hashes = new Map();
  for (const name of expected) {
    const bytes = readFileSync(join(directory, name));
    if (bytes.length < 1024 * 1024) {
      throw new Error(`${name} is unexpectedly small`);
    }
    hashes.set(name, sha256(bytes));
  }
  const result = checkDirectory({
    dir: directory,
    exes: [],
    identity: "production",
    signed: false,
    version,
  });
  for (const warning of result.warnings) {
    process.stderr.write(`${warning}\n`);
  }
  if (result.problems.length) {
    throw new Error(result.problems.join("\n"));
  }
  for (const file of ["CHANGELOG.md", "CHANGELOG.zh-CN.md"]) {
    const sections = readFileSync(join(ROOT, "docs", file), "utf8").split(
      /^## /m,
    );
    if (
      !sections.some((section) => {
        return section.trim().startsWith(`${version}\n`);
      })
    ) {
      throw new Error(`Missing ${version} section in ${file}`);
    }
  }
  for (const name of [...expected, sums]) {
    if (
      !body.includes(
        `https://github.com/${repository}/releases/download/${tag}/${name})`,
      )
    ) {
      throw new Error(`Missing versioned download link in ${notes}: ${name}`);
    }
  }
  const checksums = expected
    .map((name) => {
      return `${hashes.get(name)}  ${name}\n`;
    })
    .join("");
  const path = join(directory, sums);
  if (
    !files.some((file) => {
      return file.name === sums;
    })
  ) {
    writeFileSync(path, checksums, { flag: "wx" });
  } else if (readFileSync(path, "utf8") !== checksums) {
    throw new Error(`${sums} does not match the packages; not overwriting it`);
  }
  hashes.set(sums, sha256(checksums));
  return hashes;
};

const gh = (...args) => {
  return execFileSync("gh", args, {
    cwd: ROOT,
    encoding: "utf8",
    env: { ...process.env, GH_HOST: "github.com" },
    maxBuffer: 8 * 1024 * 1024,
  }).trim();
};
const api = (path, ...args) => {
  return JSON.parse(gh("api", `repos/${repository}/${path}`, ...args));
};

/** Never move an existing tag, even if it is an annotated tag. */
const checkTag = () => {
  const ref = api(`git/matching-refs/tags/${tag}`).find((entry) => {
    return entry.ref === `refs/tags/${tag}`;
  });
  if (!ref) {
    return;
  }
  const target =
    ref.object.type === "tag"
      ? api(`git/tags/${ref.object.sha}`).object
      : ref.object;
  if (target.type !== "commit" || target.sha !== sha) {
    throw new Error(`${tag} points at another commit; tags are never moved`);
  }
};

/** Resume an interrupted upload only when every existing file matches its local SHA-256. */
const missingAssets = (release, hashes) => {
  if (
    !release.draft ||
    release.tag_name !== tag ||
    release.target_commitish !== sha
  ) {
    throw new Error(
      `Refusing to modify a published release or a different build of ${tag}`,
    );
  }
  const missing = new Map(hashes);
  for (const asset of release.assets) {
    if (
      asset.state !== "uploaded" ||
      !missing.has(asset.name) ||
      asset.digest !== `sha256:${missing.get(asset.name)}`
    ) {
      throw new Error(
        `Unexpected or mismatched GitHub asset: ${asset.name}; not overwriting it`,
      );
    }
    missing.delete(asset.name);
  }
  return [...missing.keys()];
};

/** Create or refresh a private draft only; the maintainer publishes it from GitHub Releases. */
const uploadDraft = (hashes) => {
  const origin = execFileSync("git", ["remote", "get-url", "origin"], {
    cwd: ROOT,
    encoding: "utf8",
  }).trim();
  if (
    !/^(?:git@github\.com:|https:\/\/github\.com\/)zhihengdu\/KwikPaste(?:\.git)?$/.test(
      origin,
    )
  ) {
    throw new Error(`Expected origin to be ${repository}`);
  }
  // Notes and tooling can advance without relabelling the binaries as a newer build.
  execFileSync(
    "git",
    [
      "diff",
      "--quiet",
      sha,
      "--",
      "Cargo.toml",
      "Cargo.lock",
      "crates",
      "third_party",
      "packaging",
      "src-tauri/assets/portable.txt",
      "scripts/package-portable.ps1",
      "scripts/release/package-native.mjs",
    ],
    { cwd: ROOT },
  );
  const releases = api("releases?per_page=100", "--paginate", "--slurp").flat();
  const existing = releases.find((release) => {
    return release.tag_name === tag;
  });
  checkTag();
  const metadata = ["-f", `name=${title}`, "-F", `body=@${notes}`];
  let draft = existing;
  if (!existing) {
    if (api("git/ref/heads/main").object.sha !== sha) {
      throw new Error(
        "New drafts require the exact build commit on the Fork's main branch",
      );
    }
    if (
      releases.some((release) => {
        return (
          release.draft && !release.tag_name && release.target_commitish === sha
        );
      })
    ) {
      throw new Error(
        "An untagged draft already exists for this commit; assign its tag first",
      );
    }
    draft = api(
      "releases",
      "--method",
      "POST",
      "-f",
      `tag_name=${tag}`,
      "-f",
      `target_commitish=${sha}`,
      "-F",
      "draft=true",
      ...metadata,
    );
  }
  const missing = missingAssets(draft, hashes);
  const path = `releases/${draft.id}`;
  if (missing.length) {
    const paths = missing.map((name) => {
      return join(directory, name);
    });
    gh("release", "upload", tag, "--repo", repository, ...paths);
    draft = api(path);
  }
  if (missingAssets(draft, hashes).length) {
    throw new Error("Upload incomplete; verify the draft before retrying");
  }
  if (draft.name !== title || draft.body?.trim() !== body.trim()) {
    draft = api(path, "--method", "PATCH", ...metadata);
  }
  process.stdout.write(
    `Verified draft ${tag} at ${sha}: ${draft.html_url}\nNot published.\n`,
  );
};

const hashes = verifyLocal();
process.stdout.write(`Verified ${hashes.size} local files in ${directory}\n`);
if (values.draft) {
  uploadDraft(hashes);
}

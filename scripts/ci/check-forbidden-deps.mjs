// Production is the shipped app + local setup, not every platform in Cargo.lock.
// GPUI uses http types and a NullHttpClient. smol depends on async-net; neither is a transport here.
// Usage: node scripts/ci/check-forbidden-deps.mjs
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";

const ROOT = resolve(import.meta.dirname, "..", "..");
const TARGETS = [
  "x86_64-pc-windows-msvc",
  "aarch64-pc-windows-msvc",
  "x86_64-apple-darwin",
  "aarch64-apple-darwin",
];
const FORBIDDEN = [
  "ring",
  "rustls",
  "mdns-sd",
  "if-addrs",
  "snow",
  "spake2",
  "webp",
  "whatlang",
  "kwikpaste-ext-protocol",
  "kwikpaste-ext-ocr",
  "kwikpaste-ext-translate",
  "kwikpaste-ext-screenshot",
];

const RUNTIME_ONLY = [
  "kwikpaste-updater",
  "reqwest",
  "hyper",
  "hyper-util",
  "hyper-tls",
  "native-tls",
  "tokio-native-tls",
  "tokio-rustls",
  "ureq",
  "curl",
  "isahc",
  "surf",
  "tungstenite",
  "tokio-tungstenite",
  "hickory-resolver",
  "mdns",
  "ort",
  "ort-sys",
  "tract-onnx",
  "tesseract",
  "sentry",
  "opentelemetry",
  "webrtc",
  "libmdns",
];

/** Resolve exact names even when different versions are present in the lock file. */
const graph = (target, edges, roots) => {
  const result = spawnSync(
    "cargo",
    [
      "tree",
      "--locked",
      "--target",
      target,
      "--edges",
      edges,
      "--prefix",
      "none",
      ...roots,
    ],
    { cwd: ROOT, encoding: "utf8" },
  );
  if (result.status !== 0)
    throw new Error(`cargo tree failed for ${target}: ${result.stderr}`);
  return new Set(
    result.stdout
      .trim()
      .split(/\r?\n/)
      .map((line) => line.split(" ")[0]),
  );
};

for (const target of TARGETS) {
  const runtime = graph(target, "normal", [
    "-p",
    "kwikpaste-app",
    "--features",
    "kwikpaste-app/production-identity",
    ...(target.includes("windows") ? ["-p", "kwikpaste-setup"] : []),
  ]);
  const build = graph(target, "normal,build", ["--workspace"]);
  const tests = graph(target, "normal,build,dev", ["--workspace"]);
  // Keep existing workspace-wide exclusions, but do not ban a release tool for using HTTP.
  const offenders = [
    ...FORBIDDEN.filter((name) => tests.has(name)),
    ...RUNTIME_ONLY.filter((name) => runtime.has(name)),
    ...[...runtime].filter((name) => name.startsWith("kwikpaste-ext-")),
  ];
  process.stdout.write(
    `${target}: runtime=${runtime.size}, with workspace/build=${build.size}, with dev=${tests.size}\n`,
  );
  if (offenders.length) {
    process.stderr.write(
      `::error::${target} forbidden dependencies: ${offenders.join(", ")}\n`,
    );
    process.exitCode = 1;
  }
}

// smol/GPUI expose networking APIs transitively; fail on direct use even without a new dependency.
const calls = spawnSync(
  "git",
  [
    "grep",
    "-nE",
    "(TcpListener|TcpStream|UdpSocket|ToSocketAddrs|lookup_host|with_http_client|set_http_client|http_client\\(|WinHttp[A-Z]|InternetOpen[A-Z]|KWIKPASTE_UPDATE_(URL|PUBLIC_KEY|ENDPOINT)|paste\\.fastthree\\.com/api/|dl\\.fastthree\\.com/kwikpaste)",
    "--",
    "crates/*/src/*.rs",
  ],
  { cwd: ROOT, encoding: "utf8" },
);
if (calls.status !== 1) {
  throw new Error(
    `Review native network calls:\n${calls.stdout}${calls.stderr}`,
  );
}

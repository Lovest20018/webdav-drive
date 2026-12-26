// package.json is the release version source. Only touch our own lockfile entries.
import { readFileSync, writeFileSync } from "node:fs";
import pkg from "../package.json" with { type: "json" };

const { version, license } = pkg;
if (!/^\d+\.\d+\.\d+$/.test(version) || license !== "GPL-3.0-only")
  throw Error("Expected a numeric x.y.z version and GPL-3.0-only");

function sync(path, transform) {
  const original = readFileSync(path, "utf8");
  const next = transform(original);
  if (next === original) return;
  if (process.argv.includes("--check")) throw Error("Version mismatch in " + path);
  writeFileSync(path, next);
}

function replace(text, re, count) {
  if (Array.from(text.matchAll(re)).length !== count)
    throw Error("Unexpected number of version fields for " + re);
  return text.replace(re, (_, prefix) => prefix + version);
}

sync("package-lock.json", (text) => {
  const lock = JSON.parse(text);
  lock.version = lock.packages[""].version = version;
  lock.packages[""].license = license;
  const updated = JSON.stringify(lock, null, 2) + "\n";
  return text.includes("\r\n") ? updated.replaceAll("\n", "\r\n") : updated;
});
sync("Cargo.toml", (s) => replace(s, /(^version = ")\d+\.\d+\.\d+/gm, 1));
sync("Cargo.lock", (s) =>
  replace(s, /(^name = "webdav-(?:agent|ui)"\r?\nversion = ")\d+\.\d+\.\d+/gm, 2));
sync("src-tauri/tauri.conf.json", (s) =>
  replace(s, /("version": ")\d+\.\d+\.\d+/g, 1));
sync("README.md", (s) =>
  replace(s, /(Version-|WebDAVDrive-)\d+\.\d+\.\d+/g, 3));

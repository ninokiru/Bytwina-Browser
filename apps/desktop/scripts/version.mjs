#!/usr/bin/env node
/**
 * Nguồn sự thật duy nhất cho phiên bản Bytwina Browser.
 *
 * Vì sao cần script này:
 *  - Rust đọc version từ `Cargo.toml` (`CARGO_PKG_VERSION`), còn Tauri đọc từ
 *    `tauri.conf.json` để đặt tên bộ cài. Lệch nhau thì bộ cài ghi "0.0.5" còn
 *    màn hình Cài đặt hiện "0.0.1" — người dùng báo lỗi thì không truy vết được.
 *  - Tauri nạp `CARGO_PKG_VERSION` vào `semver::Version`, nên version trong
 *    `Cargo.toml` bắt buộc là SemVer hợp lệ; sai là build fail.
 *  - `npm ci` đòi `package.json` và `package-lock.json` cùng version.
 *
 * Nguồn chuẩn: `src-tauri/Cargo.toml` → `[package].version`.
 * Mọi nơi khác đều được ghi đồng bộ từ đó.
 *
 * Lệnh (chạy từ `apps/desktop`):
 *   npm run version:show              in bảng version hiện tại
 *   npm run version:check             exit 1 nếu các nơi lệch nhau (CI dùng lệnh này)
 *   npm run version:set -- 0.0.2      ghi đồng bộ mọi nơi
 *   npm run version:bump -- patch     tăng version rồi ghi đồng bộ
 *   node scripts/version.mjs patch-build   sinh bản vá nội bộ (dùng cho build:patch)
 */

import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const DESKTOP = join(HERE, "..");
const REPO = join(DESKTOP, "..");

// SemVer 2.0.0. Cố ý KHÔNG cho phép build metadata (+...): Cargo/Tauri so
// sánh version bằng SemVer nên hai bản chỉ khác build metadata bị coi là
// trùng nhau. Phần prerelease cũng không được dùng số có số 0 ở đầu (01).
const SEMVER_RE =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*))*))?$/;
const SEMVER_WITH_BUILD_RE =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*))*))?(?:\+([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;

const rel = (path) => relative(REPO, path).split(sep).join("/");

// ---------------------------------------------------------------- tiện ích

function readText(path) {
  return readFileSync(path, "utf8");
}

function writeText(path, text) {
  writeFileSync(path, text, "utf8");
}

/** Tách dòng mà giữ nguyên kiểu xuống dòng của tệp (CRLF hay LF). */
function splitLines(text) {
  const eol = text.includes("\r\n") ? "\r\n" : "\n";
  return { eol, lines: text.split(/\r\n|\n/) };
}

/** Kiểm tra version là SemVer hợp lệ, trả về bản đã bỏ tiền tố "v". */
function validateVersion(raw) {
  const version = String(raw ?? "").trim().replace(/^v/, "");
  if (!version) throw new Error("Thiếu version.");
  if (/\s/.test(version)) {
    throw new Error(
      `Version '${version}' chứa khoảng trắng. Cargo/Tauri cần đúng định dạng SemVer ` +
        `(không khoảng trắng), nên phần ghi chú phải viết bằng dấu gạch ngang.`,
    );
  }
  if (version.includes("+")) {
    throw new Error(
      `Version '${version}' có build metadata (+...). Build metadata không dùng được ở đây: ` +
        `Cargo/Tauri so sánh version bằng SemVer nên hai bản chỉ khác build metadata bị coi là ` +
        `trùng nhau. Hãy dùng prerelease dạng X.Y.Z-<ghi chú>.`,
    );
  }
  if (!SEMVER_RE.test(version)) {
    const prerelease = version.match(/^[^+-]+-(.+)$/);
    if (prerelease) {
      for (const id of prerelease[1].split(".")) {
        if (/^\d+$/.test(id) && id.length > 1 && id.startsWith("0")) {
          throw new Error(
            `Version '${version}' không hợp lệ: phần prerelease '${id}' là số có số 0 ở đầu. ` +
              `SemVer yêu cầu số không có số 0 ở đầu — viết '${id.replace(/^0+(?=\d)/, "")}' ` +
              `hoặc 'b${id}'.`,
          );
        }
      }
    }
    throw new Error(
      `Version '${version}' không phải SemVer hợp lệ (cần dạng X.Y.Z hoặc X.Y.Z-<prerelease>).`,
    );
  }
  return version;
}

// ------------------------------------------------------------ đọc/ghi file

function readJsonField(text, path) {
  let cur = JSON.parse(text);
  for (const key of path) {
    if (cur === null || cur === undefined) return null;
    cur = cur[key];
  }
  return typeof cur === "string" ? cur : null;
}

/**
 * Ghi một trường "version" trong JSON mà không đụng tới phần còn lại của tệp.
 * `anchor` là chuỗi đặc trưng nằm ngay trước trường cần sửa; nếu không tìm
 * thấy thì ghi lại toàn bộ JSON (2 space) — vẫn đúng nhưng diff lớn hơn.
 */
function writeJsonField(text, version, path, anchor) {
  const start = anchor ? text.indexOf(anchor) : -1;
  if (start >= 0) {
    const match = /("version"\s*:\s*")([^"]*)(")/.exec(text.slice(start));
    if (match) {
      const at = start + match.index;
      const replacement = `${match[1]}${version}${match[3]}`;
      return text.slice(0, at) + replacement + text.slice(at + match[0].length);
    }
  }
  const obj = JSON.parse(text);
  let cur = obj;
  for (let i = 0; i < path.length - 1; i += 1) cur = cur[path[i]];
  cur[path[path.length - 1]] = version;
  return `${JSON.stringify(obj, null, 2)}\n`;
}

function readCargoTomlVersion(text) {
  let inPackage = false;
  for (const raw of splitLines(text).lines) {
    const line = raw.trim();
    if (/^\[.*\]$/.test(line)) {
      inPackage = line === "[package]";
      continue;
    }
    if (inPackage) {
      const match = line.match(/^version\s*=\s*"([^"]*)"/);
      if (match) return match[1];
    }
  }
  return null;
}

function writeCargoTomlVersion(text, version) {
  const { eol, lines } = splitLines(text);
  let inPackage = false;
  let done = false;
  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i].trim();
    if (/^\[.*\]$/.test(line)) {
      inPackage = line === "[package]";
      continue;
    }
    if (inPackage && !done) {
      const match = lines[i].match(/^(\s*version\s*=\s*")([^"]*)(".*)$/);
      if (match) {
        lines[i] = `${match[1]}${version}${match[3]}`;
        done = true;
      }
    }
  }
  if (!done) throw new Error("Không tìm thấy `version` trong [package] của Cargo.toml.");
  return lines.join(eol);
}

const CARGO_LOCK_RE =
  /(\[\[package\]\]\r?\nname = "bytwina-browser"\r?\nversion = ")([^"]*)(")/;

function readCargoLockVersion(text) {
  const match = CARGO_LOCK_RE.exec(text);
  return match ? match[2] : null;
}

function writeCargoLockVersion(text, version) {
  if (!CARGO_LOCK_RE.test(text)) {
    throw new Error('Không tìm thấy gói "bytwina-browser" trong Cargo.lock.');
  }
  return text.replace(CARGO_LOCK_RE, `$1${version}$3`);
}

// --------------------------------------------------------------- danh sách

const TARGETS = [
  {
    key: "cargo-toml",
    file: "src-tauri/Cargo.toml",
    field: "[package].version",
    canonical: true,
    read: readCargoTomlVersion,
    write: writeCargoTomlVersion,
  },
  {
    key: "cargo-lock",
    file: "src-tauri/Cargo.lock",
    field: "bytwina-browser.version",
    read: readCargoLockVersion,
    write: writeCargoLockVersion,
  },
  {
    key: "tauri-conf",
    file: "src-tauri/tauri.conf.json",
    field: "version",
    read: (text) => readJsonField(text, ["version"]),
    write: (text, version) =>
      writeJsonField(text, version, ["version"], '"productName": "Bytwina Browser"'),
  },
  {
    key: "package-json",
    file: "package.json",
    field: "version",
    read: (text) => readJsonField(text, ["version"]),
    write: (text, version) =>
      writeJsonField(text, version, ["version"], '"name": "bytwina-browser-ui"'),
  },
  {
    key: "package-lock",
    file: "package-lock.json",
    field: "version",
    read: (text) => readJsonField(text, ["version"]),
    write: (text, version) =>
      writeJsonField(text, version, ["version"], '"name": "bytwina-browser-ui"'),
  },
  {
    key: "package-lock-root",
    file: "package-lock.json",
    field: 'packages[""].version',
    read: (text) => readJsonField(text, ["packages", "", "version"]),
    write: (text, version) =>
      writeJsonField(text, version, ["packages", "", "version"], '"": {'),
  },
];

function collect() {
  return TARGETS.map((target) => {
    const path = join(DESKTOP, target.file);
    const text = readText(path);
    let value = null;
    try {
      value = target.read(text);
    } catch {
      value = null;
    }
    return { ...target, path, text, value };
  });
}

// ------------------------------------------------------------------ in ấn

function renderTable(rows) {
  const headers = ["Tệp", "Trường", "Version", "Trạng thái"];
  const widths = headers.map((header, index) =>
    Math.max(header.length, ...rows.map((row) => row[index].length)),
  );
  const line = (cells) => cells.map((cell, index) => cell.padEnd(widths[index])).join("  ");
  return [
    line(headers),
    line(widths.map((width) => "-".repeat(width))),
    ...rows.map(line),
  ].join("\n");
}

function printTable(rows, canonicalValue) {
  const table = rows.map((row) => {
    let status = "khớp";
    if (row.canonical) status = "nguồn chuẩn";
    else if (row.value !== canonicalValue) status = "LỆCH";
    return [row.file, row.field, row.value ?? "(thiếu)", status];
  });
  console.log(renderTable(table));
}

// ------------------------------------------------------------------ lệnh

function cmdShow() {
  const rows = collect();
  const canonical = rows.find((row) => row.canonical);
  console.log(`Nguồn chuẩn: ${canonical.file} → [package].version`);
  console.log(`Version:     ${canonical.value ?? "(thiếu)"}`);
  console.log("");
  printTable(rows, canonical.value);
}

function cmdCheck() {
  const rows = collect();
  const canonical = rows.find((row) => row.canonical);
  const version = canonical.value;
  if (!version) {
    throw new Error(`Không đọc được version từ ${canonical.file}.`);
  }
  validateVersion(version);
  printTable(rows, version);
  const bad = rows.filter((row) => row.value !== version);
  if (bad.length > 0) {
    console.log("");
    console.log(`LỆCH ${bad.length}/${rows.length} nơi so với ${canonical.file}:`);
    for (const row of bad) {
      console.log(`  - ${row.file} (${row.field}) = ${row.value ?? "(thiếu)"}`);
    }
    console.log("");
    console.log(`Sửa bằng: npm run version:set -- ${version}`);
    process.exitCode = 1;
    return;
  }
  console.log("");
  console.log(`OK: ${rows.length}/${rows.length} nơi đều dùng version ${version}.`);
}

function cmdSet(rawVersion) {
  const version = validateVersion(rawVersion);
  const rows = collect();
  // Một tệp có thể chứa nhiều trường version (package-lock.json): luôn dùng
  // bản nội dung mới nhất đã ghi ra đĩa, không dùng lại bản cũ.
  const texts = new Map(rows.map((row) => [row.file, row.text]));
  for (const row of rows) {
    if (row.value === version) continue;
    const next = row.write(texts.get(row.file), version);
    writeText(row.path, next);
    texts.set(row.file, next);
    console.log(`  ${row.file} (${row.field}) → ${version}`);
  }
  // Đọc lại để chắc chắn tệp trên đĩa đã đúng.
  const after = collect();
  const bad = after.filter((row) => row.value !== version);
  if (bad.length > 0) {
    throw new Error(
      `Ghi xong nhưng vẫn lệch: ${bad.map((row) => row.file).join(", ")}. Kiểm tra lại tệp.`,
    );
  }
  console.log("");
  console.log(`Đã đồng bộ ${after.length} nơi ở version ${version}.`);
  console.log(`Kiểm tra lại: npm run version:check`);
}

function cmdBump(kind) {
  if (!["patch", "minor", "major"].includes(kind)) {
    throw new Error("Tham số bump phải là patch, minor hoặc major.");
  }
  const rows = collect();
  const canonical = rows.find((row) => row.canonical);
  const current = validateVersion(canonical.value);
  const core = current.split("-")[0].split(".").map(Number);
  let [major, minor, patch] = core;
  if (kind === "major") {
    major += 1;
    minor = 0;
    patch = 0;
  } else if (kind === "minor") {
    minor += 1;
    patch = 0;
  } else {
    patch += 1;
  }
  cmdSet(`${major}.${minor}.${patch}`);
}

function cmdPatchBuild() {
  const rows = collect();
  const canonical = rows.find((row) => row.canonical);
  const current = validateVersion(canonical.value);
  const core = current.split("-")[0];
  const now = new Date();
  const date = [
    String(now.getFullYear()).slice(2),
    String(now.getMonth() + 1).padStart(2, "0"),
    String(now.getDate()).padStart(2, "0"),
  ].join("");
  const rawNumber = String(process.env.BUILD_NUM ?? "1").trim();
  if (!/^\d+$/.test(rawNumber)) {
    throw new Error(`BUILD_NUM phải là số, nhận '${rawNumber}'.`);
  }
  const number = rawNumber.padStart(2, "0");
  // "b" trước số để giữ số 0 ở đầu mà vẫn là SemVer hợp lệ
  // (SemVer cấm định danh số có số 0 ở đầu, ví dụ "01").
  cmdSet(`${core}-bytw.${date}.b${number}`);
}

function main() {
  const [command = "show", ...args] = process.argv.slice(2);
  switch (command) {
    case "show":
      cmdShow();
      break;
    case "check":
      cmdCheck();
      break;
    case "set":
      cmdSet(args[0]);
      break;
    case "bump":
      cmdBump(args[0]);
      break;
    case "patch-build":
      cmdPatchBuild();
      break;
    default:
      throw new Error(
        `Lệnh không hợp lệ '${command}'. Dùng: show | check | set | bump | patch-build.`,
      );
  }
}

try {
  main();
} catch (error) {
  console.error(`LỖI: ${error instanceof Error ? error.message : String(error)}`);
  process.exitCode = 1;
}

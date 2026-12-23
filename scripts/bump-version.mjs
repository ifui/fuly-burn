#!/usr/bin/env node
// 一条命令同步全部版本号：package.json 是唯一来源，界面版本由 Vite 构建时注入。
import { readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const SEMVER =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*)?(?:\+[0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*)?$/;
const RELEASE_TYPES = ["patch", "minor", "major"];

const USAGE = `用法: npm run bump -- [patch|minor|major|版本号] [--dry-run]

不带参数时默认递增 patch；也可以直接指定 0.7.0 这样的版本号。
  npm run bump              0.6.0 -> 0.6.1
  npm run bump -- minor     0.6.0 -> 0.7.0
  npm run bump -- 1.0.0     直接指定版本号`;

const args = process.argv.slice(2);
if (args.includes("--help") || args.includes("-h")) {
  console.log(USAGE);
  process.exit(0);
}

const dryRun = args.includes("--dry-run") || args.includes("-n");
const ignoredSeparators = new Set(["--", "--dry-run", "-n"]);
const unknownFlags = args.filter((arg) => arg.startsWith("-") && !ignoredSeparators.has(arg));
if (unknownFlags.length > 0) {
  console.error(`未知参数: ${unknownFlags.join(" ")}\n\n${USAGE}`);
  process.exit(1);
}

const input = args.find((arg) => !arg.startsWith("-")) ?? "patch";

function fail(message) {
  console.error(`版本号更新失败: ${message}`);
  process.exit(1);
}

function bumpCore(version, type) {
  const [major, minor, patch] = version.split("-")[0].split("+")[0].split(".").map(Number);
  if (type === "major") return `${major + 1}.0.0`;
  if (type === "minor") return `${major}.${minor + 1}.0`;
  return `${major}.${minor}.${patch + 1}`;
}

const pkgPath = path.join(root, "package.json");
const currentVersion = JSON.parse(await readFile(pkgPath, "utf8")).version;
if (!SEMVER.test(currentVersion)) fail(`package.json 中的当前版本号不是合法 semver: ${currentVersion}`);

const targetVersion = RELEASE_TYPES.includes(input)
  ? bumpCore(currentVersion, input)
  : input.replace(/^v/, "");
if (!SEMVER.test(targetVersion)) {
  fail(`不是合法的版本号/递增类型: ${input}（可写 patch、minor、major 或 0.7.0）`);
}

function setPackageJson(text) {
  const pkg = JSON.parse(text);
  pkg.version = targetVersion;
  return `${JSON.stringify(pkg, null, 2)}\n`;
}

function setPackageLock(text) {
  const lock = JSON.parse(text);
  lock.version = targetVersion;
  if (lock.packages && lock.packages[""]) lock.packages[""].version = targetVersion;
  return `${JSON.stringify(lock, null, 2)}\n`;
}

function setCargoToml(text) {
  const eol = text.includes("\r\n") ? "\r\n" : "\n";
  const lines = text.split(eol);
  let section = "";
  let replaced = 0;
  for (let i = 0; i < lines.length; i++) {
    const sectionMatch = lines[i].match(/^\s*\[([^\]]+)\]\s*$/);
    if (sectionMatch) {
      section = sectionMatch[1].trim();
      continue;
    }
    if (section !== "package") continue;
    const versionMatch = lines[i].match(/^(\s*version\s*=\s*")([^"]*)(".*)$/);
    if (versionMatch) {
      lines[i] = `${versionMatch[1]}${targetVersion}${versionMatch[3]}`;
      replaced++;
    }
  }
  if (replaced !== 1) throw new Error(`在 [package] 中找到 ${replaced} 处 version，预期 1 处`);
  return lines.join(eol);
}

function setCargoLock(text, crateName) {
  const eol = text.includes("\r\n") ? "\r\n" : "\n";
  const lines = text.split(eol);
  let name = null;
  let replaced = 0;
  for (let i = 0; i < lines.length; i++) {
    const trimmed = lines[i].trim();
    if (trimmed === "[[package]]") {
      name = null;
      continue;
    }
    const nameMatch = trimmed.match(/^name\s*=\s*"([^"]+)"\s*$/);
    if (nameMatch) {
      name = nameMatch[1];
      continue;
    }
    if (name !== crateName) continue;
    const versionMatch = lines[i].match(/^(\s*version\s*=\s*")([^"]*)(".*)$/);
    if (versionMatch) {
      lines[i] = `${versionMatch[1]}${targetVersion}${versionMatch[3]}`;
      replaced++;
    }
  }
  if (replaced !== 1) throw new Error(`在 [[package]] ${crateName} 中找到 ${replaced} 处 version，预期 1 处`);
  return lines.join(eol);
}

function setTauriConfig(text) {
  const blockPattern = /("package"\s*:\s*\{)([^{}]*)(\})/;
  const block = text.match(blockPattern);
  if (!block) throw new Error('找不到 "package" 配置块');
  let replaced = 0;
  const blockBody = block[2].replace(/("version"\s*:\s*")[^"]*(")/, (_match, head, tail) => {
    replaced++;
    return `${head}${targetVersion}${tail}`;
  });
  if (replaced !== 1) throw new Error('在 "package" 配置块中找到 ' + replaced + " 处 version，预期 1 处");
  const result = text.replace(blockPattern, (_match, head, _body, tail) => `${head}${blockBody}${tail}`);
  const parsed = JSON.parse(result);
  if (parsed.package.version !== targetVersion) throw new Error("写回后的 tauri.conf.json 版本校验失败");
  return result;
}

const targets = [
  { file: "package.json", transform: setPackageJson },
  { file: "package-lock.json", transform: setPackageLock },
  { file: "src-tauri/Cargo.toml", transform: setCargoToml },
  { file: "src-tauri/Cargo.lock", transform: (text) => setCargoLock(text, "fuly-burn") },
  { file: "src-tauri/tauri.conf.json", transform: setTauriConfig },
];

const updates = [];
for (const target of targets) {
  const filePath = path.join(root, target.file);
  const original = await readFile(filePath, "utf8");
  let updated;
  try {
    updated = target.transform(original);
  } catch (error) {
    fail(`${target.file}: ${error.message}`);
  }
  if (updated !== original) updates.push({ file: target.file, filePath, updated });
}

if (updates.length === 0) {
  console.log(`所有文件已经是 ${targetVersion}，无需修改。`);
  process.exit(0);
}

for (const update of updates) {
  if (!dryRun) await writeFile(update.filePath, update.updated, "utf8");
  console.log(`${dryRun ? "[dry-run] " : ""}${update.file}`);
}

console.log(`\n版本 ${currentVersion} -> ${targetVersion}${dryRun ? "（未写入，去掉 --dry-run 才会生效）" : ""}`);
if (!dryRun) {
  console.log(
    `下一步：检查改动后提交（git commit -m "build: 升级版本号至${targetVersion}"）并打标签（git tag v${targetVersion}）`,
  );
}

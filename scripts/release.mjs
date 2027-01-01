import fs from 'node:fs';
import path from 'node:path';
import { execSync } from 'node:child_process';

const ROOT = process.cwd();
const args = process.argv.slice(2);
const dryRun = args.includes('--dry-run');
const noPush = args.includes('--no-push');
const explicitVersion = args.find((a) => !a.startsWith('--'));

function run(cmd) {
  return execSync(cmd, { cwd: ROOT, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
}

function parseSemver(raw) {
  const m = raw.trim().replace(/^v/, '').match(/^(\d+)\.(\d+)\.(\d+)$/);
  if (!m) return null;
  return [Number(m[1]), Number(m[2]), Number(m[3])];
}

function compareSemver(a, b) {
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return a[i] - b[i];
  }
  return 0;
}

function detectNextVersion() {
  if (explicitVersion) {
    const parsed = parseSemver(explicitVersion);
    if (!parsed) {
      throw new Error(`无效版本号：${explicitVersion}（期望格式如 1.0.5）`);
    }
    return parsed.join('.');
  }

  const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
  const candidates = [];
  const pkgVer = parseSemver(pkg.version || '0.0.0');
  if (pkgVer) candidates.push(pkgVer);

  const tags = run('git tag --list').split(/\r?\n/).filter(Boolean);
  for (const tag of tags) {
    const v = parseSemver(tag);
    if (v) candidates.push(v);
  }

  candidates.sort(compareSemver);
  const latest = candidates[candidates.length - 1] ?? [0, 0, 0];
  return `${latest[0]}.${latest[1]}.${latest[2] + 1}`;
}

function ensureCleanWorktree() {
  const status = run('git status --porcelain');
  if (status) {
    throw new Error(`工作区存在未提交改动，请先提交或暂存后再发版：\n${status}`);
  }
}

function updateJsonVersion(relPath, nextVersion, updateLockPackages = false) {
  const fullPath = path.join(ROOT, relPath);
  const raw = fs.readFileSync(fullPath, 'utf8');
  const eol = raw.includes('\r\n') ? '\r\n' : '\n';
  const obj = JSON.parse(raw);
  obj.version = nextVersion;
  if (updateLockPackages && obj.packages && obj.packages['']) {
    obj.packages[''].version = nextVersion;
  }
  fs.writeFileSync(fullPath, JSON.stringify(obj, null, 2).replace(/\n/g, eol) + eol, 'utf8');
}

function updateCargoToml(relPath, nextVersion) {
  const fullPath = path.join(ROOT, relPath);
  const raw = fs.readFileSync(fullPath, 'utf8');
  const updated = raw.replace(
    /(\[package\][\s\S]*?^version\s*=\s*")[^"]+(")/m,
    `$1${nextVersion}$2`
  );
  if (updated === raw) {
    throw new Error(`未能更新 ${relPath} 中的 [package] version`);
  }
  fs.writeFileSync(fullPath, updated, 'utf8');
}

function updateCargoLock(relPath, nextVersion) {
  const fullPath = path.join(ROOT, relPath);
  const raw = fs.readFileSync(fullPath, 'utf8');
  const updated = raw.replace(
    /(name\s*=\s*"tkfmap"\r?\nversion\s*=\s*")[^"]+(")/,
    `$1${nextVersion}$2`
  );
  if (updated === raw) {
    throw new Error(`未能更新 ${relPath} 中的 tkfmap version`);
  }
  fs.writeFileSync(fullPath, updated, 'utf8');
}

const nextVersion = detectNextVersion();
console.log(`准备发布版本：${nextVersion}（tag: ${nextVersion}）`);

if (dryRun) {
  console.log('[dry-run] 未修改任何文件或 Git 状态');
  process.exit(0);
}

ensureCleanWorktree();

const existingTags = new Set(run('git tag --list').split(/\r?\n/).filter(Boolean));
if (existingTags.has(nextVersion)) {
  throw new Error(`Tag ${nextVersion} 已存在，请检查版本号`);
}

updateJsonVersion('package.json', nextVersion);
updateJsonVersion('package-lock.json', nextVersion, true);
updateJsonVersion('src-tauri/tauri.conf.json', nextVersion);
updateCargoToml('src-tauri/Cargo.toml', nextVersion);
updateCargoLock('src-tauri/Cargo.lock', nextVersion);

const files = [
  'package.json',
  'package-lock.json',
  'src-tauri/tauri.conf.json',
  'src-tauri/Cargo.toml',
  'src-tauri/Cargo.lock',
];

execSync(`git add ${files.join(' ')}`, { cwd: ROOT, stdio: 'inherit' });
execSync(`git commit -m "chore: release ${nextVersion}"`, { cwd: ROOT, stdio: 'inherit' });
execSync(`git tag -a ${nextVersion} -m "Release ${nextVersion}"`, { cwd: ROOT, stdio: 'inherit' });

if (!noPush) {
  console.log(`正在推送分支与 tag ${nextVersion} 到 origin…`);
  execSync('git push --follow-tags', { cwd: ROOT, stdio: 'inherit' });
  console.log(`已触发 GitHub Actions 发布 Release ${nextVersion}`);
} else {
  console.log(`已创建本地提交与 tag ${nextVersion}（跳过推送，可稍后执行 git push --follow-tags）`);
}

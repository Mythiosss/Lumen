// Checks on the installer and release configuration that would otherwise only show up after a release:
// versions that disagree, an identifier change that orphans users' data and keys, missing icons,
// and signing material in the repository. Run with `npm run test:config`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const read = (p) => fs.readFileSync(path.join(root, p), 'utf8');
const conf = JSON.parse(read('src-tauri/tauri.conf.json'));
const cargoVersion = (p) => read(p).match(/^version\s*=\s*"([^"]+)"/m)[1];

test('one version everywhere', () => {
  const v = conf.version;
  assert.equal(JSON.parse(read('package.json')).version, v, 'package.json');
  assert.equal(cargoVersion('src-tauri/Cargo.toml'), v, 'src-tauri/Cargo.toml');
  assert.equal(cargoVersion('crates/lumen-core/Cargo.toml'), v, 'crates/lumen-core/Cargo.toml');
});

test('identity stays stable so upgrades find existing data and keys', () => {
  // The data folder, the credential entries and the installer's upgrade key all derive from these.
  assert.equal(conf.identifier, 'app.lumen.desktop');
  assert.equal(conf.productName, 'Lumen');
  // Releases up to 0.2.0 installed per user; changing the mode would install a second copy instead of upgrading.
  assert.equal(conf.bundle.windows.nsis.installMode, 'currentUser');
});

test('installer metadata names a publisher, not the identifier fragment', () => {
  const b = conf.bundle;
  assert.ok(b.publisher && b.publisher !== 'lumen', 'publisher (otherwise Windows shows "lumen" as the company)');
  assert.match(b.copyright, /Copyright/);
  assert.equal(b.license, 'MIT');
  assert.ok(fs.existsSync(path.join(root, 'LICENSE')), 'LICENSE file');
  assert.ok(b.shortDescription && b.longDescription);
});

test('every bundle icon exists', () => {
  for (const icon of [...conf.bundle.icon, conf.bundle.windows.nsis.installerIcon]) {
    assert.ok(fs.existsSync(path.join(root, 'src-tauri', icon)), icon);
  }
  for (const needed of ['icons/icon.ico', 'icons/icon.icns', 'icons/128x128.png']) assert.ok(conf.bundle.icon.includes(needed), needed);
});

test('no signing material or fixed certificate in the repository', () => {
  const w = conf.bundle.windows;
  // Signing, when it comes, is configured in CI from secrets; local builds stay unsigned.
  assert.equal(w.certificateThumbprint ?? null, null);
  assert.equal(w.signCommand ?? null, null);
  const tracked = execFileSync('git', ['ls-files'], { cwd: root, encoding: 'utf8' }).split('\n');
  const bad = tracked.filter((f) => /\.(pfx|p12|pvk|snk|key|cer|spc|mobileprovision)$/i.test(f));
  assert.deepEqual(bad, []);
});

test('installer branding and wording files exist and are wired in', () => {
  const n = conf.bundle.windows.nsis;
  for (const k of ['sidebarImage', 'headerImage', 'installerHooks']) assert.ok(fs.existsSync(path.join(root, 'src-tauri', n[k])), k);
  assert.ok(fs.existsSync(path.join(root, 'src-tauri', n.customLanguageFiles.English)));
  // The uninstaller must not offer to delete keys it cannot delete, and data deletion stays opt-in.
  assert.match(read('src-tauri/nsis/hooks.nsh'), /never removed/);
});

test('MSI branding and wording files exist and are wired in', () => {
  const w = conf.bundle.windows.wix;
  for (const k of ['bannerPath', 'dialogImagePath']) assert.ok(fs.existsSync(path.join(root, 'src-tauri', w[k])), k);
  const wxl = read(path.join('src-tauri', w.language['en-US'].localePath));
  // Tauri's template needs its own strings in a replacement locale file, or light fails or shows ids.
  for (const id of ['TauriLanguage', 'TauriCodepage', 'LaunchApp', 'DowngradeErrorMessage', 'PathEnvVarFeature', 'InstallAppFeature']) assert.match(wxl, new RegExp(`Id="${id}"`), id);
  assert.ok(wxl.includes("WixUI_Font_Bigger}Welcome to Lumen"), "welcome title");
  assert.match(wxl, /never removed/);
});

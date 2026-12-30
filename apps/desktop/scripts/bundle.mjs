// Builds the installers of this system: first the command line runner, which
// they contain, then the app. Called by `mise run bundle`; arguments go to
// `tauri build`.
import { execFileSync } from 'node:child_process';
import { chmodSync, copyFileSync, mkdirSync } from 'node:fs';
import path from 'node:path';

const desktop = path.resolve(import.meta.dirname, '..');
const root = path.resolve(desktop, '../..');
// Where `externalBin` in tauri.bundle.json looks: `clidog-<target>`.
const binaries = path.join(desktop, 'src-tauri/binaries');
const extension = process.platform === 'win32' ? '.exe' : '';

const UNIVERSAL = 'universal-apple-darwin';
const UNIVERSAL_PARTS = ['aarch64-apple-darwin', 'x86_64-apple-darwin'];

const args = process.argv.slice(2);
const run = (program, list, cwd = root) => execFileSync(program, list, { cwd, stdio: 'inherit' });

function hostTarget() {
  const text = execFileSync('rustc', ['-vV'], { cwd: root, encoding: 'utf8' });
  return /^host: (.+)$/m.exec(text)[1];
}

const binary = (target) => path.join(binaries, `clidog-${target}${extension}`);

function buildRunner(target) {
  // For this system without `--target`, so that the app's build shares its crates.
  const other = target !== hostTarget();
  const option = other ? ['--target', target] : [];
  run('cargo', ['build', '--release', '--locked', '-p', 'cdog_cli', ...option]);
  const folder = path.join(root, 'target', other ? target : '', 'release');
  const built = path.join(folder, `clidog${extension}`);
  copyFileSync(built, binary(target));
}

const position = args.indexOf('--target');
const target = position === -1 ? hostTarget() : args[position + 1];
mkdirSync(binaries, { recursive: true });
if (target === UNIVERSAL) {
  UNIVERSAL_PARTS.forEach(buildRunner);
  const joined = binary(UNIVERSAL);
  run('lipo', ['-create', ...UNIVERSAL_PARTS.map(binary), '-output', joined]);
  chmodSync(joined, 0o755);
  // Joining drops the signature the linker made; macOS refuses to run
  // unsigned programs on Apple Silicon.
  run('codesign', ['--force', '--sign', '-', joined]);
} else {
  buildRunner(target);
}

const tauri = path.join(desktop, 'node_modules/@tauri-apps/cli/tauri.js');
const config = ['--config', 'src-tauri/tauri.bundle.json'];
run(process.execPath, [tauri, 'build', ...config, ...args], desktop);

import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../../', import.meta.url));
const target = join(root, 'target');
const output = join(root, 'website', 'public', 'demos');
const wasmExample = join(root, 'examples', 'web');
const lockfile = readFileSync(join(root, 'Cargo.lock'), 'utf8');
const expected = lockfile.match(/(?:^|\n)name = "wasm-bindgen"\r?\nversion = "([^"]+)"/)?.[1];
if (!expected) throw new Error('Could not find the wasm-bindgen version in Cargo.lock.');

const bindgen = process.env.VETRO_WASM_BINDGEN || 'wasm-bindgen';
let installed;
try {
  installed = execFileSync(bindgen, ['--version'], { encoding: 'utf8' }).trim();
} catch {
  throw new Error(`Install the CLI with cargo install wasm-bindgen-cli --version ${expected} --locked or set VETRO_WASM_BINDGEN to its path.`);
}
if (installed !== `wasm-bindgen ${expected}`) {
  throw new Error(`Cargo.lock requires wasm-bindgen ${expected}. Found: ${installed}`);
}

execFileSync('cargo', ['build', '--locked', '-p', 'vetro-web', '--target', 'wasm32-unknown-unknown', '--target-dir', target], {
  cwd: root,
  stdio: 'inherit',
});
mkdirSync(join(output, 'fonts'), { recursive: true });
execFileSync(bindgen, [
  '--target', 'web', '--no-typescript', '--out-dir', output,
  join(target, 'wasm32-unknown-unknown', 'debug', 'vetro_web.wasm'),
], { stdio: 'inherit' });
copyFileSync(join(wasmExample, 'index.html'), join(output, 'index.html'));
for (const name of ['IBMPlexSans-Regular.ttf', 'IBMPlexSans-SemiBold.ttf', 'license.txt']) {
  copyFileSync(join(wasmExample, 'fonts', name), join(output, 'fonts', name));
}

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');
const webCrateDir = path.join(rootDir, 'crates', 'pdf-studio-web');
const distDir = path.join(rootDir, 'dist');
const cargoBinDir = path.join(os.homedir(), '.cargo', 'bin');

const env = {
  ...process.env,
  PATH: `${cargoBinDir}:${process.env.PATH || ''}`,
  VITE_SUPABASE_URL:
    process.env.VITE_SUPABASE_URL ||
    process.env.NEXT_PUBLIC_SUPABASE_URL ||
    process.env.SUPABASE_URL ||
    '',
  VITE_SUPABASE_ANON_KEY:
    process.env.VITE_SUPABASE_ANON_KEY ||
    process.env.NEXT_PUBLIC_SUPABASE_ANON_KEY ||
    process.env.SUPABASE_ANON_KEY ||
    '',
};

function hasBinary(cmd) {
  try {
    execFileSync(cmd, ['--version'], { env, stdio: 'ignore' });
    return true;
  } catch {
    return false;
  }
}

function ensureRustWasmToolchain() {
  fs.mkdirSync(cargoBinDir, { recursive: true });

  if (!hasBinary('cargo')) {
    console.log('[rust-build] Installing minimal Rust stable toolchain + wasm32-unknown-unknown...');
    execFileSync(
      'sh',
      [
        '-c',
        "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --target wasm32-unknown-unknown --profile minimal",
      ],
      { env, stdio: 'inherit' }
    );
  } else {
    execFileSync('rustup', ['target', 'add', 'wasm32-unknown-unknown'], { env, stdio: 'inherit' });
  }

  if (!hasBinary('wasm-bindgen')) {
    console.log('[rust-build] Installing wasm-bindgen-cli 0.2.130...');
    execFileSync(
      'sh',
      [
        '-c',
        'curl -sSfL https://github.com/rustwasm/wasm-bindgen/releases/download/0.2.130/wasm-bindgen-0.2.130-x86_64-unknown-linux-musl.tar.gz | tar -xz --strip-components=1 -C "$HOME/.cargo/bin" wasm-bindgen-0.2.130-x86_64-unknown-linux-musl/wasm-bindgen',
      ],
      { env, stdio: 'inherit' }
    );
  }

  if (!hasBinary('trunk')) {
    console.log('[rust-build] Installing Trunk 0.21.14...');
    execFileSync(
      'sh',
      [
        '-c',
        'curl -sSfL https://github.com/trunk-rs/trunk/releases/download/v0.21.14/trunk-x86_64-unknown-linux-musl.tar.gz | tar -xz -C "$HOME/.cargo/bin" trunk',
      ],
      { env, stdio: 'inherit' }
    );
  }
}

async function compileTailwindStylesheet() {
  const { compile, optimize } = require('@tailwindcss/node');
  const { Scanner } = require('@tailwindcss/oxide');

  const srcCss = fs.readFileSync(path.join(rootDir, 'src', 'index.css'), 'utf8');
  const compiler = await compile(srcCss, {
    base: path.join(rootDir, 'src'),
    onDependency: () => {},
  });

  const scanner = new Scanner({
    sources: [
      { base: path.join(webCrateDir, 'src'), pattern: '**/*.rs', negated: false },
      { base: path.join(rootDir, 'src'), pattern: '**/*.{ts,tsx}', negated: false },
    ],
  });

  const candidates = scanner.scan();
  const built = compiler.build(candidates);
  const minified = optimize(built, { minify: true }).code;
  fs.writeFileSync(path.join(webCrateDir, 'generated-tailwind.css'), minified, 'utf8');
}

function listFilesRecursive(dir, base = '') {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const rel = `${base}/${entry.name}`;
    return entry.isDirectory() ? listFilesRecursive(path.join(dir, entry.name), rel) : [rel];
  });
}

function generateServiceWorker() {
  const urls = listFilesRecursive(distDir)
    .filter((f) => !f.endsWith('.map') && f !== '/index.html' && f !== '/sw.js')
    .sort();
  const version = createHash('sha256').update(urls.join('\n')).digest('hex').slice(0, 12);
  const template = fs.readFileSync(path.join(rootDir, 'scripts', 'sw-template.js'), 'utf8');
  const swSource = template
    .replace('__VERSION__', version)
    .replace('__PRECACHE__', JSON.stringify(urls.map(encodeURI)));
  fs.writeFileSync(path.join(distDir, 'sw.js'), swSource, 'utf8');
}

await import('./copy-pdf-assets.mjs');
ensureRustWasmToolchain();
await compileTailwindStylesheet();

console.log('[rust-build] Building pure-Rust Leptos WASM bundle into dist/ via Trunk...');
execFileSync('trunk', ['build', '--release'], {
  cwd: webCrateDir,
  env,
  stdio: 'inherit',
});

generateServiceWorker();
console.log('[rust-build] Pure-Rust WASM build complete in dist/');

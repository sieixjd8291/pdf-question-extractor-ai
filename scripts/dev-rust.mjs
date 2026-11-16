import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import dotenv from 'dotenv';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');
const distDir = path.join(rootDir, 'dist');
const cargoBinDir = path.join(os.homedir(), '.cargo', 'bin');

for (const envFile of ['.env.development.local', '.env.local', '.env']) {
  const full = path.join(rootDir, envFile);
  if (fs.existsSync(full)) {
    dotenv.config({ path: full, override: false });
  }
}

const env = {
  ...process.env,
  PATH: `${cargoBinDir}:${process.env.PATH || ''}`,
  PORT: process.env.PORT || '3000',
  PDF_STUDIO_DIST: distDir,
};

const hasWasmBundle =
  fs.existsSync(path.join(distDir, 'index.html')) &&
  fs.readdirSync(distDir).some((f) => f.endsWith('.wasm'));

if (!hasWasmBundle || process.argv.includes('--rebuild')) {
  execFileSync(process.execPath, [path.join(__dirname, 'build-rust-wasm.mjs')], {
    cwd: rootDir,
    env,
    stdio: 'inherit',
  });
}

const releaseBin = path.join(rootDir, 'target', 'release', 'pdf-studio-server');
console.log(`[rust-dev] Starting pure-Rust Axum server (pdf-studio-server) on port ${env.PORT}...`);
const server = fs.existsSync(releaseBin)
  ? spawn(releaseBin, [], { cwd: rootDir, env, stdio: 'inherit' })
  : spawn('cargo', ['run', '--release', '-p', 'pdf-studio-server'], {
      cwd: rootDir,
      env,
      stdio: 'inherit',
    });

for (const sig of ['SIGINT', 'SIGTERM']) {
  process.on(sig, () => {
    server.kill(sig);
  });
}

server.on('exit', (code) => {
  process.exit(code ?? 0);
});

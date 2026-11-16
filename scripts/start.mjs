import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, '..');
const cargoBinDir = path.join(os.homedir(), '.cargo', 'bin');
const releaseBin = path.join(rootDir, 'target', 'release', 'pdf-studio-server');

const env = {
  ...process.env,
  PATH: `${cargoBinDir}:${process.env.PATH || ''}`,
  NODE_ENV: 'production',
  PORT: process.env.PORT || '3000',
  PDF_STUDIO_DIST: path.join(rootDir, 'dist'),
};

const child = fs.existsSync(releaseBin)
  ? spawn(releaseBin, [], { cwd: rootDir, env, stdio: 'inherit' })
  : spawn('cargo', ['run', '--release', '-p', 'pdf-studio-server'], {
      cwd: rootDir,
      env,
      stdio: 'inherit',
    });

child.on('exit', (code) => process.exit(code ?? 0));

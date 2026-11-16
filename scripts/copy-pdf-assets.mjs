import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { mkdir, cp } from 'node:fs/promises';

const require = createRequire(import.meta.url);
const source = dirname(require.resolve('pdfjs-dist/package.json'));

await mkdir('public/pdf-assets', { recursive: true });

for (const folder of ['cmaps', 'standard_fonts', 'wasm']) {
  await cp(join(source, folder), join('public/pdf-assets', folder), { recursive: true });
}

for (const file of ['pdf.min.mjs', 'pdf.worker.min.mjs']) {
  await cp(join(source, 'build', file), join('public/pdf-assets', file));
}

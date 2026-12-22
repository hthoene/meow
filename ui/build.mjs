import { cp } from 'node:fs/promises';
import { build } from 'esbuild';

await build({
  entryPoints: ['src/main.ts', 'src/main.css'],
  outdir: 'dist',
  bundle: true,
  format: 'esm',
  minify: true,
  target: 'chrome150',
});
await cp('src/index.html', 'dist/index.html');

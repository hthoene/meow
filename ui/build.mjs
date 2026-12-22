import { cp, mkdir, rm } from 'node:fs/promises';
import { build } from 'esbuild';

await rm('dist', { recursive: true, force: true });
await mkdir('dist');
await Promise.all([
  build({
    entryPoints: [
      { in: 'src/browser/main.ts', out: 'browser' },
      { in: 'src/browser/browser.css', out: 'browser' },
      { in: 'src/menus/profile-menu.ts', out: 'profile-menu' },
      { in: 'src/menus/profile-menu.css', out: 'profile-menu' },
      { in: 'src/menus/update-menu.ts', out: 'update-menu' },
      { in: 'src/menus/update-menu.css', out: 'update-menu' },
      { in: 'src/profiles/choice.ts', out: 'profile-choice' },
      { in: 'src/profiles/choice.css', out: 'profile-choice' },
      { in: 'src/settings/main.ts', out: 'settings' },
      { in: 'src/settings/settings.css', out: 'settings' },
      { in: 'src/warning/main.ts', out: 'warning' },
      { in: 'src/warning/warning.css', out: 'warning' },
    ],
    outdir: 'dist',
    bundle: true,
    format: 'esm',
    minify: true,
    target: 'chrome150',
    loader: { '.woff2': 'file' },
    assetNames: '[name]',
  }),
  cp('src/index.html', 'dist/index.html'),
  cp('src/profile-menu.html', 'dist/profile-menu.html'),
  cp('src/update-menu.html', 'dist/update-menu.html'),
  cp('src/profile-choice.html', 'dist/profile-choice.html'),
  cp('src/settings.html', 'dist/settings.html'),
  cp('src/warning.html', 'dist/warning.html'),
  cp('vendor/slop2gether-theme/fonts/OFL.txt', 'dist/MonaSans-OFL.txt'),
]);

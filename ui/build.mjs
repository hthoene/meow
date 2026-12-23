import { cp, mkdir, rm } from 'node:fs/promises';
import { build } from 'esbuild';

await rm('dist', { recursive: true, force: true });
await mkdir('dist');
const options = {
  outdir: 'dist',
  bundle: true,
  minify: true,
  target: 'chrome150',
  loader: { '.woff2': 'file' },
  assetNames: '[name]',
};
await Promise.all([
  build({
    ...options,
    format: 'esm',
    entryPoints: [
      { in: 'src/browser/main.ts', out: 'browser' },
      { in: 'src/browser/browser.css', out: 'browser' },
      { in: 'src/menus/main-menu.ts', out: 'main-menu' },
      { in: 'src/menus/main-menu.css', out: 'main-menu' },
      { in: 'src/menus/zoom-card.ts', out: 'zoom-card' },
      { in: 'src/menus/zoom-card.css', out: 'zoom-card' },
      { in: 'src/menus/profile-menu.ts', out: 'profile-menu' },
      { in: 'src/menus/profile-menu.css', out: 'profile-menu' },
      { in: 'src/menus/update-card.ts', out: 'update-card' },
      { in: 'src/menus/update-card.css', out: 'update-card' },
      { in: 'src/menus/tab-menu.ts', out: 'tab-menu' },
      { in: 'src/menus/tab-menu.css', out: 'tab-menu' },
      { in: 'src/menus/downloads-menu.ts', out: 'downloads-menu' },
      { in: 'src/menus/downloads-menu.css', out: 'downloads-menu' },
      { in: 'src/bookmarks/menu.ts', out: 'bookmarks-menu' },
      { in: 'src/bookmarks/menu.css', out: 'bookmarks-menu' },
      { in: 'src/bookmarks/actions.ts', out: 'bookmark-actions' },
      { in: 'src/bookmarks/actions.css', out: 'bookmark-actions' },
      { in: 'src/find-bar/main.ts', out: 'find-bar' },
      { in: 'src/find-bar/find-bar.css', out: 'find-bar' },
      { in: 'src/profiles/choice.ts', out: 'profile-choice' },
      { in: 'src/profiles/choice.css', out: 'profile-choice' },
      { in: 'src/settings/main.ts', out: 'settings' },
      { in: 'src/settings/settings.css', out: 'settings' },
      { in: 'src/warning/main.ts', out: 'warning' },
      { in: 'src/warning/warning.css', out: 'warning' },
    ],
  }),
  // Modules would otherwise run their scripts first.
  build({
    ...options,
    format: 'iife',
    entryPoints: [
      { in: 'src/module-page/main.ts', out: 'module-page' },
      { in: 'src/module-page/module-page.css', out: 'module-page' },
    ],
  }),
  cp('src/index.html', 'dist/index.html'),
  cp('src/main-menu.html', 'dist/main-menu.html'),
  cp('src/zoom-card.html', 'dist/zoom-card.html'),
  cp('src/profile-menu.html', 'dist/profile-menu.html'),
  cp('src/update-card.html', 'dist/update-card.html'),
  cp('src/tab-menu.html', 'dist/tab-menu.html'),
  cp('src/downloads-menu.html', 'dist/downloads-menu.html'),
  cp('src/bookmarks-menu.html', 'dist/bookmarks-menu.html'),
  cp('src/bookmark-actions.html', 'dist/bookmark-actions.html'),
  cp('src/find-bar.html', 'dist/find-bar.html'),
  cp('src/profile-choice.html', 'dist/profile-choice.html'),
  cp('src/settings.html', 'dist/settings.html'),
  cp('src/warning.html', 'dist/warning.html'),
  cp('../packaging/icon/meow-16.svg', 'dist/meow-16.svg'),
  cp('../packaging/icon/meow.svg', 'dist/meow.svg'),
  cp('vendor/slop2gether-theme/fonts/OFL.txt', 'dist/MonaSans-OFL.txt'),
]);

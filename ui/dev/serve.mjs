import { readFile } from 'node:fs/promises';
import { createServer } from 'node:http';
import { extname } from 'node:path';
import process from 'node:process';
import { URL } from 'node:url';
import { buildSync } from 'esbuild';

import '../build.mjs';

const PORT = 4173;
const TYPES = {
  '.css': 'text/css',
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.svg': 'image/svg+xml',
};
const CONNECT = 'window.meow = parent.connectMeow(window);';
const DEV_FILES = {
  '/': 'index.html',
  '/dev.css': 'dev.css',
  '/error.html': 'error.html',
  '/page.html': 'page.html',
};
/** Built from the TypeScript file of the same name. */
const DEV_SCRIPTS = ['host', 'errors'];

/** Serves the built interface and adds the stand-in on the way out, so `dist` stays clean. */
async function load(path) {
  if (path === '/connect.js') return CONNECT;
  const script = DEV_SCRIPTS.find((name) => path === `/${name}.js`);
  if (script) {
    const options = {
      entryPoints: [`dev/${script}.ts`],
      bundle: true,
      format: 'esm',
      write: false,
    };
    return buildSync(options).outputFiles[0].contents;
  }
  if (path in DEV_FILES) return readFile(`dev/${DEV_FILES[path]}`);
  const content = await readFile(`dist${path}`);
  if (extname(path) !== '.html') return content;
  return String(content).replace('<head>', '<head><script src="connect.js"></script>');
}

createServer(async (request, response) => {
  const { pathname } = new URL(request.url, 'http://localhost');
  try {
    const content = await load(pathname);
    const type = TYPES[extname(pathname) || '.html'] ?? 'application/octet-stream';
    response.writeHead(200, { 'content-type': type }).end(content);
  } catch {
    response.writeHead(404).end();
  }
}).listen(PORT, '127.0.0.1');
process.stdout.write(`http://127.0.0.1:${PORT}\n`);

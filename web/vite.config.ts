import react from '@vitejs/plugin-react';
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import type { Plugin } from 'vite';
import { defineConfig } from 'vitest/config';

const service = `http://127.0.0.1:${process.env.OWO_GIT_AGENT_PORT ?? 7421}`;

/** What the PDF viewer fetches by name: letters, fonts and picture formats. */
function pdfFiles(): Plugin {
  const source = join(import.meta.dirname, 'node_modules/pdfjs-dist');
  const files = ['cmaps', 'standard_fonts', 'wasm']
    .flatMap((folder) => readdirSync(join(source, folder)).map((name) => `${folder}/${name}`))
    // WebAssembly is not allowed here, so only its replacements are of use.
    .filter((name) => !name.startsWith('wasm/') || /nowasm_fallback\.js$|LICENSE_(PDFJS_)?(JBIG2|OPENJPEG)$/.test(name));
  return {
    name: 'pdf-files',
    generateBundle() {
      for (const name of files) {
        this.emitFile({ type: 'asset', fileName: `pdf/${name}`, source: readFileSync(join(source, name)) });
      }
    },
    configureServer(server) {
      server.middlewares.use('/pdf', (request, response, next) => {
        const name = request.url?.slice(1).replace(/\?.*$/, '') ?? '';
        if (!files.includes(name)) return next();
        if (name.endsWith('.js')) response.setHeader('content-type', 'text/javascript');
        response.end(readFileSync(join(source, name)));
      });
    },
  };
}

/**
 * When this build was made, and from which commit, such as `202612251708-6f8c721c`.
 * A `+` at the end stands for changes that were not committed. It tells two
 * builds of one version apart. The program reads it from the page it contains,
 * so both always say the same.
 */
function buildNumber(): string {
  // A release is built on several computers, and has one number everywhere.
  const given = process.env.OWO_BUILD;
  if (given) return given;
  const now = new Date();
  const parts = [now.getFullYear(), now.getMonth() + 1, now.getDate(), now.getHours(), now.getMinutes()];
  const time = parts.map((part) => String(part).padStart(2, '0')).join('');
  const git = (...args: string[]) =>
    execFileSync('git', args, { cwd: import.meta.dirname, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  try {
    const changed = git('status', '--porcelain', '--untracked-files=no') !== '';
    return `${time}-${git('rev-parse', '--short=8', 'HEAD')}${changed ? '+' : ''}`;
  } catch {
    // The source came without its history.
    return time;
  }
}

function buildFile(build: string): Plugin {
  return {
    name: 'build-file',
    generateBundle() {
      this.emitFile({ type: 'asset', fileName: 'build.txt', source: build });
    },
  };
}

export default defineConfig(({ command }) => {
  const build = command === 'build' ? buildNumber() : 'dev';
  return {
    plugins: [react(), pdfFiles(), buildFile(build)],
    define: { __BUILD__: JSON.stringify(build) },
    // The styles for formulas ask for a font that comes in a package of its own.
    resolve: {
      alias: {
        './STIXTwoMath.woff2': join(
          import.meta.dirname,
          'node_modules/@fontsource/stix-two-math/files/stix-two-math-latin-400-normal.woff2',
        ),
      },
    },
    build: {
      target: 'es2023',
      // The diagram library has a way to run styles as code. It is off unless
      // asked for, and the rules of the page forbid it anyway.
      rolldownOptions: { checks: { eval: false } },
    },
    server: {
      port: 5421,
      strictPort: true,
      // The licence lies above this folder.
      fs: { allow: ['..'] },
      proxy: {
        // The service only answers requests that come from its own address.
        '/api': { target: service, changeOrigin: true, headers: { origin: service } },
      },
    },
    test: { include: ['tests/**/*.test.ts'] },
  };
});

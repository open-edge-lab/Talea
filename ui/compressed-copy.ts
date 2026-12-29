import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { gzipSync } from 'node:zlib';
import type { Plugin } from 'vite';

/**
 * Copia dell'interfaccia già compressa, per il servizio web: la incorpora nel suo eseguibile e la dà al browser così
 * com'è. La finestra usa invece i file originali, che Tauri comprime da sé.
 */
export function compressedCopy(folder: string): Plugin {
  let root = '';
  let original = '';
  return {
    name: 'compressed-copy',
    apply: 'build',
    configResolved: (config) => {
      root = config.root;
      original = resolve(root, config.build.outDir);
    },
    closeBundle: () => {
      const copy = resolve(root, folder);
      rmSync(copy, { recursive: true, force: true });
      for (const entry of readdirSync(original, { recursive: true, withFileTypes: true })) {
        if (entry.isFile()) {
          const path = join(entry.parentPath, entry.name);
          const target = join(copy, path.slice(original.length));
          mkdirSync(dirname(target), { recursive: true });
          writeFileSync(target, gzipSync(readFileSync(path), { level: 9 }));
        }
      }
    },
  };
}

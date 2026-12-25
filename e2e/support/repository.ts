import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';

/** Repository temporaneo creato con git vero, isolato dalla configurazione del PC. */
export class TestRepository {
  readonly parent: string;
  readonly path: string;

  constructor(name: string) {
    this.parent = mkdtempSync(join(tmpdir(), 'talea-e2e-'));
    this.path = join(this.parent, name);
    mkdirSync(this.path);
    this.git('init', '--quiet', '--initial-branch=main', '--template=');
  }

  write(file: string, content: string): void {
    const path = join(this.path, file);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, content);
  }

  commit(message: string): void {
    this.git('add', '--all');
    this.git('commit', '--quiet', '--message', message);
  }

  git(...args: readonly string[]): void {
    const settings = [
      'user.name=Test User',
      'user.email=test@example.com',
      'core.autocrlf=false',
      'commit.gpgsign=false',
    ].flatMap((setting) => ['-c', setting]);
    execFileSync('git', [...settings, ...args], {
      cwd: this.path,
      env: {
        ...process.env,
        GIT_CONFIG_NOSYSTEM: '1',
        GIT_CONFIG_GLOBAL: join(this.parent, 'missing-config'),
      },
      stdio: ['ignore', 'ignore', 'inherit'],
    });
  }

  remove(): void {
    rmSync(this.parent, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
  }
}

/** Repository con un file per ogni gruppo mostrato dall'interfaccia. */
export function repositoryWithChanges(): TestRepository {
  const repository = new TestRepository('progetto è 🌱');
  repository.write('README.md', 'first\n');
  repository.write('old name.txt', 'a line long enough to be recognized after the rename\n');
  repository.commit('First commit');
  repository.write('README.md', 'second\n');
  repository.git('mv', 'old name.txt', 'nome nuovo.txt');
  repository.write('note/<b>appunti</b>.txt'.replaceAll(/[<>/]/g, '_'), 'new\n');
  return repository;
}

import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { removeFolder } from './temporary.ts';

/** Repository temporaneo creato con git vero, isolato dalla configurazione del PC. */
export class TestRepository {
  readonly parent: string;
  readonly path: string;

  constructor(name: string) {
    this.parent = mkdtempSync(join(tmpdir(), 'talea-e2e-'));
    this.path = join(this.parent, name);
    mkdirSync(this.path);
    this.git(['init', '--quiet', '--initial-branch=main', '--template=']);
  }

  /** Un altro clone dello stesso remoto, per un collega. */
  cloneFrom(remote: string): void {
    this.git(['remote', 'add', 'origin', remote]);
    this.git(['fetch', '--quiet', 'origin']);
    this.git(['switch', '--quiet', 'main']);
  }

  write(file: string, content: string): void {
    const path = join(this.path, file);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, content);
  }

  /** Il contenuto di un file della cartella di lavoro. */
  text(file: string): string {
    return readFileSync(join(this.path, file), 'utf8');
  }

  commit(message: string): void {
    this.git(['add', '--all']);
    this.git(['commit', '--quiet', '--message', message]);
  }

  /** Programma che git avvia in un certo momento. */
  hook(name: string, script: string): void {
    const file = join(this.path, '.git', 'hooks', name);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, `#!/bin/sh\n${script}\n`, { mode: 0o755 });
  }

  /** Risposta di git, senza spazi agli estremi. */
  read(args: readonly string[]): string {
    return this.run(args, '', 'pipe').trim();
  }

  git(args: readonly string[], input = ''): void {
    this.run(args, input, 'ignore');
  }

  private run(args: readonly string[], input: string, output: 'pipe' | 'ignore'): string {
    const settings = [
      'user.name=Test User',
      'user.email=test@example.com',
      'core.autocrlf=false',
      'commit.gpgsign=false',
    ].flatMap((setting) => ['-c', setting]);
    const answer = execFileSync('git', [...settings, ...args], {
      cwd: this.path,
      env: {
        ...process.env,
        GIT_CONFIG_NOSYSTEM: '1',
        GIT_CONFIG_GLOBAL: join(this.parent, 'missing-config'),
      },
      input,
      encoding: 'utf8',
      stdio: ['pipe', output, 'inherit'],
    });
    return answer ?? '';
  }

  remove(): Promise<void> {
    return removeFolder(this.parent);
  }
}

/**
 * Repository con 300 commit, più di quanti ne stiano in una pagina, e un branch poi unito.
 *
 * I commit arrivano a git tutti insieme: crearli uno per volta richiederebbe un minuto.
 */
export function repositoryWithHistory(): TestRepository {
  const repository = new TestRepository('storia');
  const start = 1_700_000_000;
  const commands = Array.from({ length: 300 }, (_, index) => {
    const number = index + 1;
    const [message, content] = [`Commit ${number}\n`, `line ${number}\n`];
    return [
      'commit refs/heads/main',
      `committer Test User <test@example.com> ${start + number * 60} +0000`,
      `data ${message.length}`,
      message,
      'M 100644 inline file.txt',
      `data ${content.length}`,
      content,
    ].join('\n');
  });
  repository.git(['fast-import', '--quiet'], commands.join('\n'));
  repository.git(['reset', '--quiet', '--hard']);
  repository.git(['checkout', '--quiet', '-b', 'feature/ramo-è-🌱', 'HEAD~1']);
  repository.write('side.txt', 'side\n');
  repository.commit('Side work');
  repository.git(['checkout', '--quiet', 'main']);
  repository.git(['merge', '--quiet', '--no-ff', '-m', 'Merge the side work', '-']);
  return repository;
}

/** Repository con un file per ogni gruppo mostrato dall'interfaccia. */
export function repositoryWithChanges(): TestRepository {
  const repository = new TestRepository('progetto è 🌱');
  repository.write('README.md', 'first\n');
  repository.write('old name.txt', 'a line long enough to be recognized after the rename\n');
  repository.commit('First commit');
  repository.write('README.md', 'second\n');
  repository.git(['mv', 'old name.txt', 'nome nuovo.txt']);
  repository.write('note/<b>appunti</b>.txt'.replaceAll(/[<>/]/g, '_'), 'new\n');
  return repository;
}

/**
 * Repository in cui `git` registra il testo in maiuscolo. Senza quel filtro il file di lavoro sembra
 * modificato.
 */
export function repositoryWithFilter(): TestRepository {
  const repository = new TestRepository('con filtri');
  repository.git(['config', 'filter.upper.clean', 'tr a-z A-Z']);
  repository.write('.gitattributes', '*.md filter=upper\n');
  repository.write('README.md', 'first\n');
  repository.commit('First commit');
  // Riscritto uguale: cambia solo la data, e git deve confrontare il contenuto.
  repository.write('README.md', 'first\n');
  return repository;
}

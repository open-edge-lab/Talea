import { type ChildProcess, spawn } from 'node:child_process';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline';
import { taleaExecutable } from './service.ts';

const EXECUTABLE = process.platform === 'win32' ? 'services.exe' : 'services';

export type Service = 'github' | 'gitlab';

/** GitHub e GitLab finti, con un progetto `serra/firmware` che ha già due richieste di unione. */
export class TestHosting {
  readonly addresses: Readonly<Record<Service, string>>;
  private readonly process: ChildProcess;
  private readonly answers: AsyncIterator<string>;

  private constructor(
    process: ChildProcess,
    answers: AsyncIterator<string>,
    addresses: Readonly<Record<Service, string>>,
  ) {
    this.process = process;
    this.answers = answers;
    this.addresses = addresses;
  }

  static async start(): Promise<TestHosting> {
    const program = join(dirname(taleaExecutable()), 'examples', EXECUTABLE);
    const started = spawn(program, { stdio: ['pipe', 'pipe', 'inherit'], windowsHide: true });
    const answers = createInterface({ input: started.stdout })[Symbol.asyncIterator]();
    const first = await answers.next();
    return new TestHosting(started, answers, JSON.parse(first.value));
  }

  /** Da dare a Talea, perché parli con questi al posto di quelli veri. */
  get environment(): Readonly<Record<string, string>> {
    const { github, gitlab } = this.addresses;
    return { TALEA_TEST_SERVICES: `${github},${gitlab}` };
  }

  /** Conferma un codice, come farebbe l'utente sul sito. */
  async confirm(service: Service, code: string, login: string): Promise<void> {
    await this.run({ do: 'confirm', service, code, login });
  }

  async isOpen(service: Service, number: number): Promise<boolean> {
    return (await this.run({ do: 'is_open', service, number })) === true;
  }

  async branches(service: Service, project: string): Promise<unknown> {
    return this.run({ do: 'branches', service, project });
  }

  /** Un comando alla volta: le risposte arrivano in ordine. */
  private async run(command: Readonly<Record<string, unknown>>): Promise<unknown> {
    this.process.stdin?.write(`${JSON.stringify(command)}\n`);
    const answer = await this.answers.next();
    return JSON.parse(answer.value);
  }

  /** Finiti i comandi finisce anche il programma. */
  async stop(): Promise<void> {
    if (this.process.exitCode === null) {
      const exited = new Promise((done) => this.process.once('exit', done));
      this.process.stdin?.end();
      await exited;
    }
  }
}

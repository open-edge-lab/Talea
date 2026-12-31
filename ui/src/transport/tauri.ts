import { Channel, invoke } from '@tauri-apps/api/core';
import type { RawAnswer } from './transport';
import { transportOver } from './transport';

/** Collegamento usato dalla finestra desktop: chiama il motore nello stesso processo. */
export const tauriTransport = transportOver({
  send: (name, input) => command('call_operation', { name, input }),
  listen: async (repository, { onStart, onMessage }, signal) => {
    const changes = new Channel<unknown>(onMessage);
    const answer = await command('watch_repository', { repository, changes });
    if (answer.succeeded === false) {
      return answer;
    }
    onStart();
    await aborted(signal);
    return command('unwatch_repository', { number: answer.content });
  },
});

/** Come chiedere se chiudere la finestra davvero. */
export interface ClosingQuestion {
  readonly title: string;
  readonly explanation: string;
  readonly yes: string;
  readonly no: string;
}

/** Da qui in poi la finestra lo chiede prima di chiudersi. Con `null` si chiude subito. */
export async function askBeforeClosing(question: ClosingQuestion | null): Promise<void> {
  await command('ask_before_closing', { question });
}

function command(name: string, input: Record<string, unknown>): Promise<RawAnswer> {
  return invoke<unknown>(name, input).then(
    (content) => ({ succeeded: true, content }),
    // Tauri consegna come rifiuto l'errore restituito dal comando Rust.
    (error: unknown) => ({ succeeded: false, content: error }),
  );
}

function aborted(signal: AbortSignal): Promise<void> {
  return new Promise((done) => {
    if (signal.aborted === true) {
      done();
    }
    signal.addEventListener('abort', () => done(), { once: true });
  });
}

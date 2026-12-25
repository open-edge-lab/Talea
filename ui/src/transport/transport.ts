import { type AppError, isAppError, type Operations, outputGuards } from '../generated/api';

export type OperationName = keyof Operations;
export type InputOf<N extends OperationName> = Operations[N]['input'];
export type OutputOf<N extends OperationName> = Operations[N]['output'];

/**
 * Esito di una chiamata al motore.
 *
 * I fallimenti previsti sono valori, non eccezioni: chi chiama è obbligato a gestirli.
 */
export type Result<T> =
  { readonly ok: true; readonly value: T } | { readonly ok: false; readonly failure: Failure };

export type Failure =
  /** Il motore ha rifiutato la richiesta o non è riuscito a completarla. */
  | { readonly kind: 'engine'; readonly error: AppError }
  /** Il motore non ha risposto. */
  | { readonly kind: 'unreachable'; readonly detail: string }
  /** La risposta non ha la forma attesa: di solito il servizio è stato aggiornato. */
  | { readonly kind: 'unexpected_answer'; readonly detail: string };

/** Collegamento fra interfaccia e motore, uguale per finestra desktop e browser. */
export interface Transport {
  call<N extends OperationName>(name: N, input: InputOf<N>): Promise<Result<OutputOf<N>>>;
}

/** Risposta appena ricevuta, di cui si sa solo se è un successo o un errore. */
export interface RawAnswer {
  readonly succeeded: boolean;
  readonly content: unknown;
}

/** Invia una chiamata; solleva un'eccezione se il motore non è raggiungibile. */
export type Send = (name: OperationName, input: unknown) => Promise<RawAnswer>;

/** Costruisce un collegamento a partire dal solo modo di inviare le chiamate. */
export function transportOver(send: Send): Transport {
  return {
    call<N extends OperationName>(name: N, input: InputOf<N>): Promise<Result<OutputOf<N>>> {
      return receive<OutputOf<N>>(() => send(name, input), outputGuards[name]);
    },
  };
}

/** Attende una risposta e ne controlla la forma prima di consegnarla. */
export async function receive<T>(
  request: () => Promise<RawAnswer>,
  isExpected: (content: unknown) => content is T,
): Promise<Result<T>> {
  let answer: RawAnswer;
  try {
    answer = await request();
  } catch (error: unknown) {
    return { ok: false, failure: { kind: 'unreachable', detail: String(error) } };
  }
  const { succeeded, content } = answer;
  if (succeeded === true && isExpected(content) === true) {
    return { ok: true, value: content };
  }
  if (succeeded === false && isAppError(content) === true) {
    return { ok: false, failure: { kind: 'engine', error: content } };
  }
  return { ok: false, failure: { kind: 'unexpected_answer', detail: describe(content) } };
}

function describe(content: unknown): string {
  const text = typeof content === 'string' ? content : JSON.stringify(content);
  return String(text).slice(0, 200);
}

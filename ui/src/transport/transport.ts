import {
  type AppError,
  isAppError,
  isRepositoryChange,
  type Operations,
  outputGuards,
  type RepositoryChange,
  type RepositoryId,
} from '../generated/api';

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

/** Chi vuole sapere quando un repository cambia. */
export interface ChangeListener {
  /** Da qui in poi nessuna novità va persa. */
  readonly onStart: () => void;
  readonly onChange: (change: RepositoryChange) => void;
}

/** Collegamento fra interfaccia e motore, uguale per finestra desktop e browser. */
export interface Transport {
  call<N extends OperationName>(name: N, input: InputOf<N>): Promise<Result<OutputOf<N>>>;
  /**
   * Segue le novità di un repository aperto finché `signal` non dice di smettere.
   *
   * Termina con il motivo per cui si è interrotta, oppure con `null` se è stato `signal`.
   */
  watch(
    repository: RepositoryId,
    listener: ChangeListener,
    signal: AbortSignal,
  ): Promise<Failure | null>;
}

/** Risposta appena ricevuta, di cui si sa solo se è un successo o un errore. */
export interface RawAnswer {
  readonly succeeded: boolean;
  readonly content: unknown;
}

/** Messaggi in arrivo dal motore, di cui non si conosce ancora la forma. */
export interface RawListener {
  readonly onStart: () => void;
  readonly onMessage: (content: unknown) => void;
}

/** Il solo modo di scambiare dati con il motore, diverso per finestra e browser. */
export interface Wire {
  /** Invia una chiamata; solleva un'eccezione se il motore non è raggiungibile. */
  readonly send: (name: OperationName, input: unknown) => Promise<RawAnswer>;
  /**
   * Riceve messaggi finché `signal` non dice di smettere. Restituisce la risposta con cui il motore
   * rifiuta l'ascolto; solleva un'eccezione se il collegamento si interrompe.
   */
  readonly listen: (
    repository: RepositoryId,
    listener: RawListener,
    signal: AbortSignal,
  ) => Promise<RawAnswer>;
}

export function transportOver({ send, listen }: Wire): Transport {
  return {
    call<N extends OperationName>(name: N, input: InputOf<N>): Promise<Result<OutputOf<N>>> {
      return receive<OutputOf<N>>(() => send(name, input), outputGuards[name]);
    },
    async watch(repository, { onStart, onChange }, signal) {
      const onMessage = (content: unknown) => {
        // Un messaggio incomprensibile vale come "può essere cambiato tutto".
        const isKnown = isRepositoryChange(content);
        onChange(isKnown === true ? content : { references: true, files: true });
      };
      const isEnd = (content: unknown): content is null => content === null;
      const ended = await receive(() => listen(repository, { onStart, onMessage }, signal), isEnd);
      if (signal.aborted === true) {
        return null;
      }
      return ended.ok === true
        ? { kind: 'unreachable', detail: 'the engine stopped reporting changes' }
        : ended.failure;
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

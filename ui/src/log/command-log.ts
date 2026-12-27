import type { LoggedCommand } from '../generated/api';
import { shellWord } from './shell-word';

/** Quanti se ne tengono a pannello aperto. Il motore ne ricorda altrettanti. */
const MOST_COMMANDS = 1000;

export type ShownCommands = 'changes' | 'all';

/** Comandi eseguiti per una stessa azione, dal più vecchio. */
export interface Action {
  readonly key: string;
  /** Operazione chiesta al motore. Manca se il lavoro continua in sottofondo. */
  readonly operation: string | null;
  readonly commands: readonly LoggedCommand[];
}

/** Aggiunge le novità. Un comando già noto intanto è finito: conta l'ultima versione. */
export function withNews(
  known: readonly LoggedCommand[],
  news: readonly LoggedCommand[],
): readonly LoggedCommand[] {
  const byId = new Map([...known, ...news].map((command) => [command.id, command]));
  return [...byId.values()].sort((first, second) => first.id - second.id).slice(-MOST_COMMANDS);
}

/** Raccoglie i comandi per azione, anche se nel frattempo ne sono partiti altri. */
export function actionsOf(
  commands: readonly LoggedCommand[],
  shown: ShownCommands,
): readonly Action[] {
  const actions = new Map<string, Action>();
  for (const command of commands) {
    if (shown === 'all' || command.isChange === true) {
      const { operation, request, id } = command;
      const key = request ?? `background-${id}`;
      const known = actions.get(key)?.commands ?? [];
      actions.set(key, { key, operation, commands: [...known, command] });
    }
  }
  return [...actions.values()];
}

/** Come lo si scriverebbe nel terminale. */
export function textOf({ arguments: words, files }: LoggedCommand): string {
  const separator = files.length === 0 ? [] : ['--'];
  return ['git', ...words, ...separator, ...files].map(shellWord).join(' ');
}

/** In una lettura, un codice diverso da zero di solito vuol dire solo "no". */
export function isRefused({ ending, isChange }: LoggedCommand): boolean {
  if (ending === null || isChange === false) {
    return ending?.outcome.kind === 'not_started';
  }
  return ending.outcome.kind !== 'exited' || ending.outcome.code !== 0;
}

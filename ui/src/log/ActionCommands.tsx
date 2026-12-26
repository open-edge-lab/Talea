import { memo } from 'react';
import { Icon } from '../components/Icon';
import { Revealed } from '../components/Revealed';
import type { LoggedCommand } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { LogMessages } from '../i18n/log/messages';
import { type Action, textOf } from './command-log';

/** Un'azione e i comandi con cui Talea l'ha eseguita. */
export function ActionCommands(props: { readonly action: Action }) {
  const { log } = useMessages();
  const { operation, commands } = props.action;
  const [first] = commands;
  return (
    <section className="py-1.5">
      <h3 className="flex gap-3 pr-4 pl-8.5 text-xs text-muted">
        {first !== undefined && <time>{log.time(first.startedAt)}</time>}
        <span className="font-semibold">{nameOf(operation, log)}</span>
      </h3>
      <ol>
        {commands.map((command) => (
          <CommandRow key={command.id} command={command} />
        ))}
      </ol>
    </section>
  );
}

function nameOf(operation: string | null, log: LogMessages): string {
  if (operation === null) {
    return log.background;
  }
  const names: Readonly<Record<string, string>> = log.operations;
  return names[operation] ?? log.reading(operation);
}

/** Un comando finito non cambia più: non serve ridisegnarlo a ogni novità. */
const CommandRow = memo(function CommandRow(props: { readonly command: LoggedCommand }) {
  const { command } = props;
  const answer = command.ending?.answer ?? '';
  const line = (
    <>
      <span className="log-marker">{answer !== '' && <Icon name="right" isSmall={true} />}</span>
      <CommandText command={command} />
      <Outcome command={command} />
    </>
  );
  if (answer === '') {
    return <li className="log-command">{line}</li>;
  }
  return (
    <li>
      <details open={isRefused(command)}>
        <summary className="log-command">{line}</summary>
        <pre className="log-answer">
          <Revealed text={answer} />
        </pre>
      </details>
    </li>
  );
});

function CommandText(props: { readonly command: LoggedCommand }) {
  const { log } = useMessages();
  const { command } = props;
  const others = command.fileCount - command.files.length;
  return (
    <code className="min-w-0 flex-1 break-words">
      <Revealed text={textOf(command)} />
      {others > 0 && <span className="text-muted"> {log.otherFiles(others)}</span>}
      {command.hasInput === true && (
        <span className="text-muted" title={log.inputHint}>
          {' '}
          {log.input}
        </span>
      )}
    </code>
  );
}

/** Durata ed esito. Quando manca, il comando è ancora in corso. */
function Outcome(props: { readonly command: LoggedCommand }) {
  const { log } = useMessages();
  const { ending } = props.command;
  if (ending === null) {
    return <span className="shrink-0 text-changed">{log.running}</span>;
  }
  const { outcome, elapsedMs } = ending;
  const color = isRefused(props.command) === true ? 'text-removed' : 'text-muted';
  return (
    <span className={`flex shrink-0 items-center gap-2 ${color}`}>
      {outcome.kind === 'exited' && outcome.code === 0 ? (
        <span className="text-added" title={log.succeeded}>
          <Icon name="check" isSmall={true} />
        </span>
      ) : (
        describe(outcome, log)
      )}
      <span className="w-14 text-right">{log.duration(elapsedMs)}</span>
    </span>
  );
}

type Ending = NonNullable<LoggedCommand['ending']>;

function describe(outcome: Ending['outcome'], log: LogMessages): string {
  switch (outcome.kind) {
    case 'exited':
      return outcome.code === null ? log.stopped : log.exitCode(outcome.code);
    case 'stopped':
      return log.stopped;
    case 'not_started':
      return log.notStarted;
  }
}

/** In una lettura, un codice diverso da zero di solito vuol dire solo "no". */
function isRefused({ ending, isChange }: LoggedCommand): boolean {
  if (ending === null || isChange === false) {
    return ending?.outcome.kind === 'not_started';
  }
  return ending.outcome.kind !== 'exited' || ending.outcome.code !== 0;
}

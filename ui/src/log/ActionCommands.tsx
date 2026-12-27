import { memo } from 'react';
import { Icon } from '../components/Icon';
import { Revealed } from '../components/Revealed';
import type { LoggedCommand } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { LogMessages } from '../i18n/log/messages';
import { type Action, isRefused, textOf } from './command-log';
import { Outcome } from './Outcome';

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

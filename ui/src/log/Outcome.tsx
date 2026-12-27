import { Icon } from '../components/Icon';
import type { LoggedCommand } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { LogMessages } from '../i18n/log/messages';
import { isRefused } from './command-log';

/** Durata ed esito. Quando manca, il comando è ancora in corso. */
export function Outcome(props: { readonly command: LoggedCommand }) {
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

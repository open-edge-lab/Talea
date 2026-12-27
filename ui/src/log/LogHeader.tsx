import { Choice } from '../components/Choice';
import { Icon } from '../components/Icon';
import { Revealed } from '../components/Revealed';
import type { LoggedCommand } from '../generated/api';
import { useMessages } from '../i18n/language';
import { type ShownCommands, textOf } from './command-log';
import { Outcome } from './Outcome';
import type { LogView } from './use-log-view';

/** Titolo del log, che lo riduce e lo riapre. Da ridotto è tutto ciò che resta, con l'ultimo comando. */
export function LogHeader(props: {
  readonly isCollapsed: boolean;
  /** Elemento con l'elenco dei comandi. */
  readonly listId: string;
  readonly shown: ShownCommands;
  readonly last: LoggedCommand | undefined;
  readonly onChoose: (shown: ShownCommands) => void;
  readonly onShow: (view: LogView) => void;
}) {
  const { log } = useMessages();
  const { isCollapsed, last, onShow } = props;
  return (
    <header className="log-header" data-collapsed={isCollapsed}>
      <h2 className="shrink-0 font-[650]">
        <button
          type="button"
          aria-expanded={!isCollapsed}
          aria-controls={props.listId}
          title={isCollapsed === true ? log.expand : log.collapse}
          onClick={() => onShow(isCollapsed === true ? 'open' : 'collapsed')}
          className="log-title"
        >
          <Icon name={isCollapsed === true ? 'right' : 'down'} isSmall={true} />
          {log.title}
        </button>
      </h2>
      {isCollapsed === true && last !== undefined && (
        <div className="flex min-w-0 items-baseline gap-4 text-[12.5px]">
          <code className="truncate">
            <Revealed text={textOf(last)} />
          </code>
          <Outcome command={last} />
        </div>
      )}
      <div className="ml-auto flex shrink-0 items-center gap-2">
        {isCollapsed === false && (
          <Choice
            label={log.shown}
            options={[
              { value: 'changes', label: log.changes },
              { value: 'all', label: log.all },
            ]}
            value={props.shown}
            onChange={props.onChoose}
          />
        )}
        <button
          type="button"
          className="tool relative h-7 px-1.5"
          title={log.close}
          aria-label={log.close}
          onClick={() => onShow('closed')}
        >
          <Icon name="close" />
        </button>
      </div>
    </header>
  );
}

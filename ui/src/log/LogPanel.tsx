import { type RefObject, useEffect, useLayoutEffect, useMemo, useRef } from 'react';
import { Choice } from '../components/Choice';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import { useMessages } from '../i18n/language';
import { usePreference } from '../state/use-preference';
import { ActionCommands } from './ActionCommands';
import { actionsOf } from './command-log';
import { useCommandLog } from './use-command-log';

const SHOWN = ['changes', 'all'] as const;
/** Distanza dalla fine entro cui si considera di essere in fondo. */
const NEAR_END = 24;

/** Comandi git che Talea esegue sul repository aperto, mentre li esegue. */
export function LogPanel(props: { readonly onClose: () => void }) {
  const { log } = useMessages();
  const { commands, failure } = useCommandLog();
  const [shown, setShown] = usePreference('log.shown', SHOWN, 'changes');
  const actions = useMemo(() => actionsOf(commands, shown), [commands, shown]);
  const list = useRef<HTMLDivElement>(null);
  useFollowedEnd(list, actions);

  return (
    <section aria-label={log.title} className="log">
      <header className="flex h-10 shrink-0 items-center gap-3 border-b border-line pr-2 pl-4">
        <h2 className="truncate font-[650]">{log.title}</h2>
        <div className="ml-auto flex shrink-0 items-center gap-2">
          <Choice
            label={log.shown}
            options={[
              { value: 'changes', label: log.changes },
              { value: 'all', label: log.all },
            ]}
            value={shown}
            onChange={setShown}
          />
          <button
            type="button"
            className="tool"
            title={log.close}
            aria-label={log.close}
            onClick={props.onClose}
          >
            <Icon name="close" />
          </button>
        </div>
      </header>
      {failure !== null && (
        <div className="p-3">
          <FailureNotice failure={failure} />
        </div>
      )}
      <div ref={list} className="min-h-0 flex-1 overflow-auto py-1.5">
        {actions.length === 0 ? (
          <p className="px-4 py-2 text-muted">
            {commands.length === 0 ? log.nothing : log.noChanges}
          </p>
        ) : (
          actions.map((action) => <ActionCommands key={action.key} action={action} />)
        )}
      </div>
    </section>
  );
}

/** Tiene in vista la fine di un elenco che cresce, finché chi guarda non torna indietro. */
function useFollowedEnd(list: RefObject<HTMLElement | null>, content: unknown): void {
  const isAtEnd = useRef(true);
  useEffect(() => {
    const { current: scrolled } = list;
    const notice = () => {
      if (scrolled !== null) {
        const below = scrolled.scrollHeight - scrolled.scrollTop - scrolled.clientHeight;
        isAtEnd.current = below <= NEAR_END;
      }
    };
    scrolled?.addEventListener('scroll', notice, { passive: true });
    return () => scrolled?.removeEventListener('scroll', notice);
  }, [list]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: si scorre proprio quando cambia il contenuto
  useLayoutEffect(() => {
    if (isAtEnd.current === true && list.current !== null) {
      list.current.scrollTop = list.current.scrollHeight;
    }
  }, [list, content]);
}

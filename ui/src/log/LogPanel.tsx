import { useId, useMemo, useRef } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { useMessages } from '../i18n/language';
import { usePreference } from '../state/use-preference';
import { PanelHandle } from '../workspace/PanelHandle';
import { ActionCommands } from './ActionCommands';
import { actionsOf } from './command-log';
import { LogHeader } from './LogHeader';
import { useCommandLog } from './use-command-log';
import { useFollowedEnd } from './use-followed-end';
import { useLogHeight } from './use-log-height';
import type { LogView } from './use-log-view';

const SHOWN = ['changes', 'all'] as const;
/** Altezza del log ridotto: il titolo e la riga che lo separa dal grafo. */
const BAR_HEIGHT = 37;

/** Comandi git che Talea esegue sul repository aperto, mentre li esegue. */
export function LogPanel(props: {
  readonly isCollapsed: boolean;
  readonly onShow: (view: LogView) => void;
}) {
  const { isCollapsed, onShow } = props;
  const { log } = useMessages();
  const { commands, failure } = useCommandLog();
  const [shown, setShown] = usePreference('log.shown', SHOWN, 'changes');
  const actions = useMemo(() => actionsOf(commands, shown), [commands, shown]);
  const { height, limits, choose } = useLogHeight();
  const listId = useId();
  const list = useRef<HTMLDivElement>(null);
  useFollowedEnd(list, actions);
  const size = isCollapsed === true ? BAR_HEIGHT : height;

  return (
    <section aria-label={log.title} className="log" style={{ height: size }}>
      <PanelHandle
        label={log.title}
        side="bottom"
        size={size}
        limits={limits}
        onResize={(chosen) => {
          choose(chosen);
          onShow('open');
        }}
        onCollapse={() => {
          // Per ridurlo lo si è stretto fino in fondo: riaprendolo torna alto com'era prima di afferrarlo.
          choose(height);
          onShow('collapsed');
        }}
      />
      <LogHeader
        isCollapsed={isCollapsed}
        listId={listId}
        shown={shown}
        last={actions.at(-1)?.commands.at(-1)}
        onChoose={setShown}
        onShow={onShow}
      />
      {failure !== null && isCollapsed === false && (
        <div className="p-3">
          <FailureNotice failure={failure} />
        </div>
      )}
      {/* Nascosto senza toglierlo: riaprendo il log si ritrova lo stesso punto. */}
      <div
        ref={list}
        id={listId}
        className={`min-h-0 flex-1 overflow-auto ${isCollapsed === true ? 'invisible' : ''}`}
      >
        {actions.length === 0 ? (
          <p className="px-4 py-3.5 text-muted">
            {commands.length === 0 ? log.nothing : log.noChanges}
          </p>
        ) : (
          <div className="py-1.5">
            {actions.map((action) => (
              <ActionCommands key={action.key} action={action} />
            ))}
          </div>
        )}
      </div>
    </section>
  );
}

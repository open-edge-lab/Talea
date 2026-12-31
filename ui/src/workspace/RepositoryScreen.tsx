import { type RefObject, useEffect, useRef, useState } from 'react';
import { NoticeBar } from '../changes/NoticeBar';
import { ConflictEditor } from '../conflicts/ConflictEditor';
import { DetailsPanel } from '../details/DetailsPanel';
import { DifferenceView } from '../diff/DifferenceView';
import { Graph } from '../graph/Graph';
import { useMessages } from '../i18n/language';
import { LogPanel } from '../log/LogPanel';
import { useLogView } from '../log/use-log-view';
import { MenuProvider } from '../menus/MenuProvider';
import { LeftBehindBar } from '../paused/LeftBehindBar';
import { PausedBar } from '../paused/PausedBar';
import { CurrentQuestion } from '../questions/CurrentQuestion';
import { ReferencesPanel } from '../references/ReferencesPanel';
import { useAutomaticFetch } from '../remotes/use-automatic-fetch';
import { useFreshRequests } from '../requests/use-fresh-requests';
import { ResultsBar } from '../search/ResultsBar';
import { isForInputMethod } from '../state/input-method';
import { usePreference } from '../state/use-preference';
import { useActions, useWorkspace, useWorkspaceState } from './context';
import { Footer } from './Footer';
import { PanelHandle } from './PanelHandle';
import type { RepositoryOpener } from './RepositoryMenu';
import { Toolbar } from './Toolbar';
import { PANEL_LIMITS, usePanelSizes } from './use-panel-sizes';

/** Sotto questa larghezza il pannello dei riferimenti parte chiuso, per lasciare spazio al grafo. */
const NARROW_WINDOW = 860;

/** Schermata di un repository: riferimenti, storia, dettaglio. */
export function RepositoryScreen(props: { readonly opener: RepositoryOpener }) {
  const messages = useMessages();
  const [sizes, setSizes] = usePanelSizes();
  const [log, setLog] = useLogView();
  const [isShowingReferences, setIsShowingReferences] = useState(
    () => window.innerWidth > NARROW_WINDOW,
  );
  const opened = useWorkspaceState((state) => state.opened);
  const searchInput = useRef<HTMLInputElement>(null);
  useShortcuts(searchInput);
  const [automatic, setAutomatic] = usePreference('automatic-fetch', ['on', 'off'], 'on');
  useAutomaticFetch(automatic === 'on');
  useFreshRequests(automatic === 'on');

  return (
    <MenuProvider>
      <div
        className="workspace"
        style={{
          '--references': `${isShowingReferences === true ? sizes.references : 0}px`,
          '--details': `${sizes.details}px`,
        }}
      >
        <Toolbar
          opener={props.opener}
          searchInput={searchInput}
          onToggleReferences={() => setIsShowingReferences(!isShowingReferences)}
          isFetchingAlone={automatic === 'on'}
          onFetchAlone={(isOn) => setAutomatic(isOn === true ? 'on' : 'off')}
        />
        {isShowingReferences === true && (
          <>
            <ReferencesPanel />
            <PanelHandle
              label={messages.references.title}
              side="left"
              size={sizes.references}
              limits={PANEL_LIMITS}
              onResize={(references) => setSizes({ references })}
            />
          </>
        )}
        <main className="workspace-center">
          <PausedBar />
          <LeftBehindBar />
          <div className="relative flex min-h-0 flex-1 flex-col">
            {/* Nascosto senza toglierlo: al ritorno si ritrova lo stesso punto. */}
            <div className={opened === null ? 'contents' : 'invisible contents'}>
              <ResultsBar />
              <Graph isCovered={opened !== null} />
            </div>
            {opened?.kind === 'difference' && <DifferenceView file={opened.file} />}
            {opened?.kind === 'conflict' && <ConflictEditor key={opened.path} path={opened.path} />}
          </div>
        </main>
        <PanelHandle
          label={messages.details.title}
          side="right"
          size={sizes.details}
          limits={PANEL_LIMITS}
          onResize={(details) => setSizes({ details })}
        />
        <DetailsPanel />
        {log !== 'closed' && <LogPanel isCollapsed={log === 'collapsed'} onShow={setLog} />}
        <Footer
          isLogOpen={log === 'open'}
          onToggleLog={() => setLog(log === 'open' ? 'closed' : 'open')}
        />
        <NoticeBar />
        <CurrentQuestion />
      </div>
    </MenuProvider>
  );
}

const TYPING = [HTMLInputElement, HTMLTextAreaElement, HTMLSelectElement];

/** Tasti validi in tutta la schermata. */
function useShortcuts(searchInput: RefObject<HTMLInputElement | null>): void {
  const { store } = useWorkspace();
  const actions = useActions();
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (isForInputMethod(event) === true) {
        return;
      }
      const isTyping = TYPING.some((field) => event.target instanceof field);
      if (event.key === '/' && isTyping === false) {
        event.preventDefault();
        searchInput.current?.focus();
      }
      // In un campo di testo vale l'annulla del campo.
      if (event.key === 'z' && (event.ctrlKey || event.metaKey) && isTyping === false) {
        event.preventDefault();
        // Tenendolo premuto il sistema lo ripete, ma chi lo preme vuole annullare una cosa sola.
        if (event.repeat === false) {
          void store.changes.actions.undo();
        }
      }
      if (event.key === 'Escape') {
        if (store.state.getState().opened !== null) {
          actions.closeFile();
        } else if (store.state.getState().request !== null) {
          actions.closeRequest();
        } else if (store.state.getState().query !== null) {
          actions.clearSearch();
        }
      }
    };
    document.addEventListener('keydown', onKeyDown);
    return () => document.removeEventListener('keydown', onKeyDown);
  }, [store, actions, searchInput]);
}

import { useCallback, useMemo, useRef, useState } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { rowsIn, useVisibleRows } from '../components/use-visible-rows';
import type { References } from '../generated/api';
import { useMessages } from '../i18n/language';
import { RequestsSection } from '../requests/RequestsSection';
import { useLoaded } from '../state/use-loaded';
import { useHistoryState, useWorkspace, useWorkspaceState } from '../workspace/context';
import { REFERENCE_ROW_HEIGHT, ReferenceRow } from './ReferenceRow';
import { panelRows } from './rows';

/** Branch, remoti, worktree, stash e tag. */
export function ReferencesPanel() {
  const { references: messages } = useMessages();
  const references = useWorkspaceState((state) => state.references);
  const [filter, setFilter] = useState('');
  return (
    <nav
      aria-label={messages.title}
      className="flex min-h-0 flex-col border-r border-line bg-panel"
    >
      <div className="px-2.5 py-2">
        <input
          type="search"
          value={filter}
          onChange={(event) => setFilter(event.target.value)}
          placeholder={messages.find}
          aria-label={messages.find}
          autoComplete="off"
          spellCheck={false}
          className="field w-full"
        />
      </div>
      <RequestsSection filter={filter.trim().toLowerCase()} />
      {references.kind === 'failed' && (
        <div className="px-2.5">
          <FailureNotice failure={references.failure} />
        </div>
      )}
      {references.kind === 'ready' && (
        <ReferenceList references={references.value} filter={filter.trim().toLowerCase()} />
      )}
    </nav>
  );
}

function ReferenceList(props: { readonly references: References; readonly filter: string }) {
  const { references, filter } = props;
  const distances = useWorkspaceState((state) => state.distances);
  const remotes = useWorkspaceState((state) => state.remotes);
  const leftOut = useWorkspaceState((state) => state.leftOut);
  const colors = useBranchColors();
  const [toggled, setToggled] = useState<ReadonlySet<string>>(new Set());
  const viewport = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const rows = useMemo(
    () => panelRows(references, { remotes, leftOut }, distances, { filter, toggled }),
    [references, remotes, leftOut, distances, filter, toggled],
  );
  const range = useVisibleRows(viewport, list, {
    count: rows.length,
    rowHeight: REFERENCE_ROW_HEIGHT,
  });
  const toggle = (key: string) => {
    const next = new Set(toggled);
    if (next.delete(key) === false) {
      next.add(key);
    }
    setToggled(next);
  };
  return (
    <div ref={viewport} className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto">
      <div ref={list} className="relative" style={{ height: rows.length * REFERENCE_ROW_HEIGHT }}>
        {rowsIn(range).map((index) => {
          const row = rows[index];
          return (
            row !== undefined && (
              <ReferenceRow
                key={row.key}
                row={row}
                top={index * REFERENCE_ROW_HEIGHT}
                isFiltering={filter !== ''}
                color={row.kind === 'reference' ? colors.get(row.item.branch ?? '') : undefined}
                onToggle={toggle}
              />
            )
          );
        })}
      </div>
    </div>
  );
}

/** Colore nel grafo della linea di ogni branch, per nome completo. */
function useBranchColors(): ReadonlyMap<string, number> {
  const { transport, repository } = useWorkspace();
  const view = useHistoryState((state) => state.view);
  const revision = useHistoryState((state) => state.revision);
  const load = useCallback(
    () => transport.call('history.colors', { repository: repository.id, view }),
    [transport, repository, view],
  );
  const colors = useLoaded(load, { subject: repository, version: revision });
  return useMemo(
    () =>
      new Map(
        colors.kind === 'ready' ? colors.value.map(({ branch, color }) => [branch, color]) : [],
      ),
    [colors],
  );
}

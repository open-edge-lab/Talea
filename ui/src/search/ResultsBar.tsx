import { Choice } from '../components/Choice';
import { Icon } from '../components/Icon';
import { ShortenedName } from '../components/ShortenedName';
import { useMessages } from '../i18n/language';
import { useActions, useWorkspaceState } from '../workspace/context';

/** Ciò che limita quello che si vede nel grafo, con il modo di tornare a vedere tutto. */
export function ResultsBar() {
  const { search: messages } = useMessages();
  const actions = useActions();
  const isSearching = useWorkspaceState((state) => state.query !== null);
  const hidden = useWorkspaceState((state) => state.hidden);
  const isolated = useWorkspaceState((state) => state.isolated);
  if (isSearching === false && isolated === null && hidden.size === 0) {
    return null;
  }
  return (
    <div className="flex min-h-10 shrink-0 flex-wrap items-center gap-x-1 border-b border-line bg-panel px-2 pl-3.5">
      {isSearching === true && <Results />}
      <span className="flex-1" />
      {isolated !== null && (
        <Chip onRemove={() => actions.isolate(null)}>{messages.only(shortName(isolated))}</Chip>
      )}
      {hidden.size > 0 && isolated === null && (
        <Chip onRemove={actions.showAllBranches}>{messages.hiddenBranches(hidden.size)}</Chip>
      )}
      {isSearching === true && <Chip onRemove={actions.clearSearch}>{messages.clear}</Chip>}
    </div>
  );
}

function Results() {
  const { search: messages } = useMessages();
  const actions = useActions();
  const matches = useWorkspaceState((state) => state.matches);
  const path = useWorkspaceState((state) => state.query?.path ?? '');
  const isOnlyMatches = useWorkspaceState((state) => state.isOnlyMatches);
  const count = matches?.length ?? 0;
  return (
    <>
      <span role="status" className="min-w-36">
        {matches === null ? (
          <span className="appear-late text-muted">{messages.searching}</span>
        ) : (
          messages.matches(count)
        )}
      </span>
      {path !== '' && (
        <span className="mr-2 flex max-w-80 min-w-0 text-muted" title={path}>
          <ShortenedName name={path} />
        </span>
      )}
      <span className="flex">
        <Step label={messages.previous} icon="up" isDisabled={count === 0} direction={-1} />
        <Step label={messages.next} icon="down" isDisabled={count === 0} direction={1} />
      </span>
      <Choice
        label={messages.display}
        options={[
          { value: 'highlight', label: messages.highlight },
          { value: 'only', label: messages.onlyMatches },
        ]}
        value={isOnlyMatches === true ? 'only' : 'highlight'}
        onChange={(value) => actions.setOnlyMatches(value === 'only')}
      />
    </>
  );
}

function Step(props: {
  readonly label: string;
  readonly icon: 'up' | 'down';
  readonly isDisabled: boolean;
  readonly direction: 1 | -1;
}) {
  const actions = useActions();
  return (
    <button
      type="button"
      title={props.label}
      aria-label={props.label}
      disabled={props.isDisabled}
      onClick={() => void actions.goToMatch(props.direction)}
      className="tool disabled:opacity-40"
    >
      <Icon name={props.icon} />
    </button>
  );
}

function Chip(props: { readonly onRemove: () => void; readonly children: string }) {
  return (
    <button type="button" onClick={props.onRemove} className="tool">
      {props.children}
      <Icon name="close" isSmall />
    </button>
  );
}

/** Da `refs/heads/main` a `main`, da `refs/remotes/origin/main` a `origin/main`. */
function shortName(reference: string): string {
  return reference.replace(/^refs\/(heads|remotes)\//, '');
}

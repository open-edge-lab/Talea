import type { RefObject } from 'react';
import { Icon } from '../components/Icon';
import { ShortenedName } from '../components/ShortenedName';
import type { Head } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { Messages } from '../i18n/messages';
import { shortDistance } from '../references/ReferenceRow';
import { NetworkPair } from '../remotes/NetworkPair';
import { SearchBox } from '../search/SearchBox';
import { toggleTheme } from '../theme';
import { useActions, useChanges, useChangesState, useWorkspaceState } from './context';
import { countChanges } from './files';
import { RepositoryMenu, type RepositoryOpener } from './RepositoryMenu';

/** Repository, branch corrente, ricerca e comandi generali. */
export function Toolbar(props: {
  readonly opener: RepositoryOpener;
  readonly searchInput: RefObject<HTMLInputElement | null>;
  readonly onToggleReferences: () => void;
}) {
  const { toolbar } = useMessages();
  const actions = useActions();
  return (
    <header className="flex min-w-0 items-center gap-1.5 border-b border-line bg-panel px-2.5">
      <IconButton
        icon="panel"
        label={toolbar.toggleReferences}
        onClick={props.onToggleReferences}
      />
      <RepositoryMenu opener={props.opener} />
      <CurrentBranch />
      <UndoButton />
      <ReceiveButton />
      <BranchButton />
      <StashButton />
      <IconButton icon="refresh" label={toolbar.refresh} onClick={() => void actions.refresh()} />
      <SearchBox input={props.searchInput} />
      <IconButton icon="theme" label={toolbar.theme} onClick={toggleTheme} />
    </header>
  );
}

function IconButton(props: {
  readonly icon: 'panel' | 'refresh' | 'theme';
  readonly label: string;
  readonly onClick: () => void;
}) {
  return (
    <button
      type="button"
      title={props.label}
      aria-label={props.label}
      onClick={props.onClick}
      className="tool"
    >
      <Icon name={props.icon} />
    </button>
  );
}

/** Riporta indietro l'ultima modifica fatta con Talea. */
function UndoButton() {
  const { undo } = useMessages().changing;
  const changes = useChanges();
  const next = useChangesState((state) => state.undo);
  const isPaused = useWorkspaceState(
    ({ status }) => status?.kind === 'ready' && status.value.paused !== null,
  );
  const nothing = isPaused === true ? undo.paused : undo.nothing;
  return (
    <button
      type="button"
      title={next === null ? nothing : undo.next(next.change)}
      disabled={next === null}
      onClick={(event) => {
        // Il secondo clic di un doppio clic annullerebbe anche la modifica precedente, e indietro non si torna.
        if (event.detail <= 1) {
          void changes.undo();
        }
      }}
      className="tool"
    >
      <Icon name="undo" />
      <span className="max-[1040px]:sr-only">{undo.button}</span>
    </button>
  );
}

/** Chiede al remoto se c'è qualcosa di nuovo. */
function ReceiveButton() {
  const { remotes } = useMessages();
  const changes = useChanges();
  return (
    <NetworkPair
      button="receive"
      icon="receive"
      label={remotes.receive.button}
      hint={remotes.receive.hint}
      describe={({ phase }) => remotes.receiving[phase]}
      onRun={() => void changes.fetch()}
    />
  );
}

function BranchButton() {
  const { toolbar } = useMessages().changing;
  const changes = useChanges();
  const head = useWorkspaceState(({ references }) =>
    references.kind === 'ready' && references.value.head.kind !== 'unborn'
      ? references.value.head.commit
      : null,
  );
  return (
    <button
      type="button"
      title={toolbar.branchHint}
      disabled={head === null}
      onClick={() => head !== null && void changes.createBranch(head)}
      className="tool"
    >
      <Icon name="branch" />
      <span className="max-[1040px]:sr-only">{toolbar.branch}</span>
    </button>
  );
}

function StashButton() {
  const { toolbar } = useMessages().changing;
  const changes = useChanges();
  const canStash = useWorkspaceState(
    ({ status }) =>
      status?.kind === 'ready' && status.value.paused === null && countChanges(status.value) > 0,
  );
  return (
    <button
      type="button"
      title={toolbar.stashHint}
      disabled={canStash === false}
      onClick={() => void changes.stash()}
      className="tool"
    >
      <Icon name="stash" />
      <span className="max-[1040px]:sr-only">{toolbar.stash}</span>
    </button>
  );
}

/** Branch su cui si lavora: un clic riporta al suo ultimo commit. */
function CurrentBranch() {
  const messages = useMessages();
  const actions = useActions();
  const references = useWorkspaceState((state) => state.references);
  const distances = useWorkspaceState((state) => state.distances);
  if (references.kind !== 'ready') {
    return null;
  }
  const { head } = references.value;
  const distance = head.kind === 'branch' ? distances.get(head.name) : undefined;
  return (
    <button
      type="button"
      title={messages.toolbar.goToHead}
      disabled={head.kind === 'unborn'}
      onClick={() => head.kind !== 'unborn' && void actions.goTo(head.commit)}
      className="tool min-w-0"
    >
      <span className="text-trunk">
        <Icon name="branch" />
      </span>
      <span data-testid="head" className="min-w-0">
        <ShortenedName name={describeHead(head, messages)} />
      </span>
      {distance !== undefined && <span className="text-muted">{shortDistance(distance)}</span>}
    </button>
  );
}

function describeHead(head: Head, { head: messages }: Messages): string {
  switch (head.kind) {
    case 'branch':
      return head.name;
    case 'detached':
      return messages.detached(head.commit.slice(0, 7));
    case 'unborn':
      return messages.unborn(head.name);
  }
}

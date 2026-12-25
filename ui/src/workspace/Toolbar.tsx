import type { RefObject } from 'react';
import { Icon } from '../components/Icon';
import { OpenRepositoryForm } from '../components/OpenRepositoryForm';
import { Popup } from '../components/Popup';
import { ShortenedName } from '../components/ShortenedName';
import type { Head } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { Messages } from '../i18n/messages';
import { shortDistance } from '../references/ReferenceRow';
import { SearchBox } from '../search/SearchBox';
import type { OpeningState } from '../state/repository-store';
import { toggleTheme } from '../theme';
import type { Shell } from '../transport/session';
import { useActions, useWorkspace, useWorkspaceState } from './context';

export interface RepositoryOpener {
  readonly shell: Shell;
  readonly opening: OpeningState;
  readonly open: (path: string) => Promise<boolean>;
}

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

function RepositoryMenu(props: { readonly opener: RepositoryOpener }) {
  const { opener } = props;
  const { repository } = useWorkspace();
  const { toolbar } = useMessages();
  return (
    <Popup
      title={toolbar.openAnother}
      label={
        <>
          <strong className="max-w-60 truncate font-[650]">{repository.name}</strong>
          <Icon name="down" isSmall />
        </>
      }
      className="tool"
      panelClassName="left-0 w-120 p-4"
    >
      {(close) => (
        <OpenRepositoryForm
          shell={opener.shell}
          opening={opener.opening}
          onOpen={async (path) => {
            if ((await opener.open(path)) === true) {
              close();
            }
          }}
        />
      )}
    </Popup>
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

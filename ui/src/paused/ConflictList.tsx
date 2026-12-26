import { useId } from 'react';
import { Icon } from '../components/Icon';
import type { ConflictSide, Resolution, WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useActions, useChanges } from '../workspace/context';
import { filesOfList, type ListedFile } from '../workspace/files';
import type { Sides } from './sides';
import { useSides } from './use-sides';

/** Caratteri di un nome come `main` o `develop`. */
const SHORT_NAME = 8;

/** File in conflitto o già risolto. */
interface Conflict {
  readonly path: string;
  /** Che cosa ne hanno fatto le due parti, o come è stato risolto. */
  readonly about: string;
  /** `null` se è ancora da risolvere. */
  readonly resolution: Resolution | null;
  /** Vero se quello che c'è ora nel file non è ancora stato segnato come risolto. */
  readonly isOutdated: boolean;
  /** Ciò che si apre con un clic sul nome. */
  readonly file: ListedFile | undefined;
}

/** File con due versioni, ognuno con le scelte possibili. */
export function ConflictList(props: { readonly status: WorkTreeStatus }) {
  const { status } = props;
  const titleId = useId();
  const { paused: messages } = useMessages().changing;
  const sides = useSides(status);
  const staged = filesOfList(status, 'staged');
  const open = filesOfList(status, 'conflicted');
  const changed = new Set(filesOfList(status, 'unstaged').map(({ path }) => path));
  const conflicts: readonly Conflict[] = [
    ...status.conflicted.map(({ path, conflict }) => ({
      path,
      about: messages.about[conflict](sides),
      resolution: null,
      isOutdated: true,
      file: open.find((file) => file.path === path),
    })),
    ...status.resolved.map(({ path, resolution }) => ({
      path,
      about: messages.resolution(resolution, sides),
      resolution,
      isOutdated: changed.has(path),
      file: staged.find((file) => file.path === path),
    })),
  ];
  // Un file risolto resta dov'era: l'elenco non deve saltare sotto il puntatore.
  const sorted = [...conflicts].sort((one, other) => (one.path < other.path ? -1 : 1));
  const left = status.conflicted.length;
  return (
    sorted.length > 0 && (
      <section aria-labelledby={titleId}>
        <p className="px-4 pb-3 text-muted">{messages.hint}</p>
        <h2
          id={titleId}
          className="flex items-baseline gap-2 border-t border-line px-4 pt-2.5 pb-1.5 font-[650]"
        >
          {messages.list}
          <span className="font-normal text-muted">
            {left === 0 ? messages.allResolved : messages.toResolve(left)}
          </span>
        </h2>
        <ul>
          {sorted.map((conflict) => (
            <ConflictRow key={conflict.path} conflict={conflict} sides={sides} />
          ))}
        </ul>
      </section>
    )
  );
}

function ConflictRow(props: { readonly conflict: Conflict; readonly sides: Sides }) {
  const { path, about, resolution, isOutdated, file } = props.conflict;
  const { paused: messages } = useMessages().changing;
  const actions = useActions();
  const changes = useChanges();
  const start = path.lastIndexOf('/') + 1;
  const isResolved = resolution !== null;
  return (
    <li className="conflict">
      <button
        type="button"
        title={`${about}: ${path}`}
        disabled={file === undefined}
        onClick={() => file !== undefined && actions.openFile(file)}
        className="conflict-file"
      >
        <span className={isResolved === true ? 'text-added' : 'text-removed'}>
          <Icon name={isResolved === true ? 'check' : 'warning'} isSmall />
        </span>
        <span className="flex min-w-0">
          <span className="min-w-0 shrink-60 truncate text-muted">{path.slice(0, start)}</span>
          <span className="min-w-0 truncate">{path.slice(start)}</span>
        </span>
      </button>
      <p className="pl-6 text-muted">{about}</p>
      <div className="flex min-w-0 items-center gap-2 pl-6 whitespace-nowrap">
        {messages.keep}
        <div className="conflict-choices">
          <Version {...props} side="ours" />
          <Version {...props} side="theirs" />
          <button
            type="button"
            onClick={() => void changes.editConflict(path)}
            className="shrink-0"
          >
            {messages.edit}
          </button>
        </div>
      </div>
      {isOutdated === true && (
        <button
          type="button"
          onClick={() => void changes.resolveConflict(path)}
          className="link ml-6 justify-self-start text-muted hover:text-text"
        >
          {messages.resolve}
        </button>
      )}
    </li>
  );
}

/** Tiene la versione di una parte. Premuto di nuovo, rimette il file in conflitto. */
function Version(props: {
  readonly conflict: Conflict;
  readonly sides: Sides;
  readonly side: ConflictSide;
}) {
  const { conflict, sides, side } = props;
  const { path, resolution } = conflict;
  const { paused: messages } = useMessages().changing;
  const changes = useChanges();
  const isChosen = resolution === side;
  const name = sides[side];
  return (
    <button
      type="button"
      aria-pressed={isChosen}
      title={messages.keepVersion(name)}
      // Se manca spazio si accorcia solo un nome lungo: due corti ci stanno sempre.
      className={name.length <= SHORT_NAME ? 'shrink-0' : undefined}
      onClick={() =>
        void (isChosen === true ? changes.reopenConflict(path) : changes.chooseVersion(path, side))
      }
    >
      {name}
    </button>
  );
}

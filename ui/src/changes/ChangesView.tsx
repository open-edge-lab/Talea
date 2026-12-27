import { type RefObject, useRef } from 'react';
import { Icon, type IconName } from '../components/Icon';
import { FileList } from '../details/FileList';
import type { WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { ConflictList } from '../paused/ConflictList';
import { canCommit } from '../paused/can-commit';
import { useSides } from '../paused/use-sides';
import { useChanges } from '../workspace/context';
import {
  type ChangeList,
  countChanges,
  filesOfList,
  isRepository,
  type ListedFile,
} from '../workspace/files';
import { CommitBox } from './CommitBox';
import { FilterNotice } from './FilterNotice';

/** File cambiati dopo l'ultimo commit, e il riquadro per registrarli. */
export function ChangesView(props: { readonly status: WorkTreeStatus }) {
  const { status } = props;
  const viewport = useRef<HTMLDivElement>(null);
  const { details, changing } = useMessages();
  const sides = useSides(status);
  const { paused } = status;
  const heading = paused === null ? null : changing.paused.heading(paused.kind, sides);
  const isFree = canCommit(status);
  return (
    // Se il pannello è troppo basso scorre tutto: il pulsante del commit resta sempre raggiungibile.
    <div className="flex h-full flex-col overflow-x-hidden overflow-y-auto">
      <div ref={viewport} className="min-h-24 flex-1 overflow-x-hidden overflow-y-auto">
        {/* Un solo figlio: chi disegna solo le righe visibili ne osserva l'altezza. */}
        <div>
          <h1 className="px-4 pt-4 pb-3 text-[17px] leading-[1.3] font-[650] wrap-anywhere">
            {heading ?? details.localChanges}
          </h1>
          <ConflictList status={status} />
          {status.unstaged.length > 0 && <FilterNotice status={status} />}
          {countChanges(status) + status.resolved.length === 0 ? (
            <p className="px-4 text-muted">{details.clean}</p>
          ) : (
            <Lists status={status} viewport={viewport} isFree={isFree} />
          )}
        </div>
      </div>
      {/* Di solito un commit concluderebbe anche l'operazione in pausa: quello si fa dalla sua striscia. */}
      {isFree === true && <CommitBox status={status} />}
    </div>
  );
}

interface ListsProps {
  readonly status: WorkTreeStatus;
  readonly viewport: RefObject<HTMLElement | null>;
  /** Falso se prima vanno risolti dei conflitti, o conclusa un'operazione ferma a metà. */
  readonly isFree: boolean;
}

function Lists({ status, viewport, isFree }: ListsProps) {
  const { changing, sections } = useMessages();
  const { files: messages } = changing;
  const changes = useChanges();
  const unstaged = filesOfList(status, 'unstaged');
  const staged = filesOfList(status, 'staged');
  const discardable = [...unstaged, ...staged].filter((file) => isRepository(file) === false);
  const commandsOf = (file: ListedFile) => <Commands file={file} />;
  return (
    <>
      <FileList
        title={sections.unstaged}
        files={unstaged}
        lineCounts={null}
        viewport={viewport}
        commandsOf={commandsOf}
        commands={
          unstaged.length > 0 && (
            <>
              {isFree === true && status.paused === null && (
                <Link
                  label={messages.discardAll}
                  onClick={() => changes.discardAll(new Set(discardable.map(keyOf)).size)}
                />
              )}
              <Link label={messages.stageAll} onClick={() => changes.stage(unstaged)} />
            </>
          )
        }
      />
      {unstaged.length === 0 && <Empty text={messages.everythingStaged} />}
      <FileList
        title={sections.staged}
        files={staged}
        lineCounts={null}
        viewport={viewport}
        commandsOf={commandsOf}
        commands={
          // In stage c'è anche ciò che arriva dall'altro branch: togliendolo, l'unione lo perderebbe.
          staged.length > 0 &&
          isFree === true && (
            <Link label={messages.unstageAll} onClick={() => changes.unstage(staged)} />
          )
        }
      />
      {staged.length === 0 && isFree === true && <Empty text={messages.nothingStaged} />}
    </>
  );
}

/** Un file con una parte in stage e una no compare in due elenchi, ma è uno solo. */
function keyOf({ path }: ListedFile): string {
  return path;
}

function Empty(props: { readonly text: string }) {
  return <p className="px-4 pb-3 text-muted">{props.text}</p>;
}

function Link(props: { readonly label: string; readonly onClick: () => Promise<void> }) {
  return (
    <button
      type="button"
      onClick={() => void props.onClick()}
      className="link text-muted hover:text-text"
    >
      {props.label}
    </button>
  );
}

const STAGED: ChangeList = 'staged';

function Commands(props: { readonly file: ListedFile }) {
  const { file } = props;
  const { files: messages } = useMessages().changing;
  const changes = useChanges();
  if (file.source.kind === STAGED) {
    return (
      <Command
        icon="minus"
        label={messages.unstage}
        file={file}
        onClick={() => changes.unstage([file])}
      />
    );
  }
  return (
    <>
      {isRepository(file) === false && (
        <Command
          icon="discard"
          label={messages.discard}
          file={file}
          onClick={() => changes.discard([file])}
        />
      )}
      <Command
        icon="plus"
        label={messages.stage}
        file={file}
        onClick={() => changes.stage([file])}
      />
    </>
  );
}

function Command(props: {
  readonly icon: IconName;
  readonly label: string;
  readonly file: ListedFile;
  readonly onClick: () => Promise<void>;
}) {
  return (
    <button
      type="button"
      title={props.label}
      aria-label={`${props.label}: ${props.file.path}`}
      onClick={() => void props.onClick()}
    >
      <Icon name={props.icon} />
    </button>
  );
}

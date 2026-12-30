import type { ReactNode, RefObject } from 'react';
import { AuthorPicture } from '../accounts/AuthorPicture';
import { Icon } from '../components/Icon';
import { useNow } from '../components/use-now';
import type { CommitDetails, CommitId, Signature } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useMenu } from '../menus/MenuProvider';
import { useActions, useWorkspaceState } from '../workspace/context';
import type { CommitContents } from '../workspace/workspace-state';
import { FileList } from './FileList';
import { paragraphs } from './paragraphs';
import { type CopyOutcome, useCopy } from './use-copy';

/** Messaggio, dati e file di un commit. */
export function CommitView(props: {
  readonly contents: CommitContents;
  readonly viewport: RefObject<HTMLElement | null>;
}) {
  const { details, files, lineCounts } = props.contents;
  const messages = useMessages();
  return (
    <>
      <div className="px-4 pt-4 pb-4.5">
        <h1 className="mb-2 text-[17px] leading-[1.3] font-[650] wrap-anywhere">
          {details.subject}
        </h1>
        {paragraphs(details.body).map((paragraph, index) => (
          <p
            // biome-ignore lint/suspicious/noArrayIndexKey: i paragrafi di un commit non cambiano mai
            key={index}
            className="mb-2.5 whitespace-pre-line wrap-anywhere"
          >
            {paragraph}
          </p>
        ))}
        <Actions details={details} />
        <Facts details={details} />
      </div>
      {files.length === 0 ? (
        <p className="border-t border-line px-4 py-3 text-muted">{messages.details.noFiles}</p>
      ) : (
        <FileList
          title={messages.details.changedFiles(files.length)}
          files={files}
          lineCounts={lineCounts}
          viewport={props.viewport}
        />
      )}
    </>
  );
}

/** Le stesse azioni del tasto destro, per chi non lo usa. */
function Actions(props: { readonly details: CommitDetails }) {
  const { id, subject } = props.details;
  const { menus } = useMessages().changing;
  const openMenu = useMenu();
  const isStash = useIsStash(id);
  return (
    isStash === false && (
      <button
        type="button"
        aria-haspopup="menu"
        onClick={(event) => {
          const { left, bottom } = event.currentTarget.getBoundingClientRect();
          openMenu({ clientX: left, clientY: bottom + 4 }, { kind: 'commit', commit: id, subject });
        }}
        className="button h-7 px-2.5"
      >
        {menus.ofCommit}
        <Icon name="down" isSmall />
      </button>
    )
  );
}

function useIsStash(id: CommitId): boolean {
  return useWorkspaceState(
    ({ references }) =>
      references.kind === 'ready' && references.value.stashes.some(({ commit }) => commit === id),
  );
}

function Facts(props: { readonly details: CommitDetails }) {
  const { author, committer, parents, id } = props.details;
  const { details, dates } = useMessages();
  const now = useNow();
  const isStash = useIsStash(id);
  return (
    <dl className="mt-3.5 grid grid-cols-[max-content_minmax(0,1fr)] gap-x-3.5 gap-y-1.25">
      <Fact name={details.author}>
        <span className="flex items-center gap-1.75">
          <AuthorPicture name={author.name} email={author.email} commit={id} />
          <Person signature={author} />
        </span>
      </Fact>
      {committer.name !== author.name && (
        <Fact name={details.committer}>
          <Person signature={committer} />
        </Fact>
      )}
      <Fact name={details.date}>
        {dates.full(author.at)}{' '}
        <span className="text-muted">{`(${dates.elapsed(author.at, now)})`}</span>
      </Fact>
      <Fact name="SHA">
        <CommitCode id={id} />
      </Fact>
      {isStash === true ? (
        // Gli altri genitori di uno stash sono contenitori interni di git, senza senso per chi legge.
        <Fact name={details.stashedOn}>
          <Parents ids={parents.slice(0, 1)} />
        </Fact>
      ) : (
        <Fact name={details.parents(parents.length)}>
          <Parents ids={parents} />
        </Fact>
      )}
    </dl>
  );
}

function Fact(props: { readonly name: string; readonly children: ReactNode }) {
  return (
    <>
      <dt className="text-muted">{props.name}</dt>
      <dd className="min-w-0 wrap-anywhere">{props.children}</dd>
    </>
  );
}

function Person(props: { readonly signature: Signature }) {
  const { name, email } = props.signature;
  return <span title={email}>{name}</span>;
}

function CommitCode(props: { readonly id: CommitId }) {
  const { details } = useMessages();
  const { outcome, copy } = useCopy();
  const outcomes: Readonly<Record<CopyOutcome, string>> = {
    copied: details.copied,
    failed: details.copyFailed,
  };
  return (
    <>
      <button
        type="button"
        title={details.copyId}
        onClick={() => void copy(props.id)}
        className="link font-mono text-[12.5px]"
      >
        {shortId(props.id)}
      </button>{' '}
      <span role="status" className="text-muted">
        {outcome !== null && outcomes[outcome]}
      </span>
    </>
  );
}

function Parents(props: { readonly ids: readonly CommitId[] }) {
  const { details } = useMessages();
  const actions = useActions();
  if (props.ids.length === 0) {
    return details.noParents;
  }
  return (
    <span className="flex flex-wrap gap-x-3">
      {props.ids.map((id) => (
        <button
          key={id}
          type="button"
          onClick={() => void actions.goTo(id)}
          className="link font-mono text-[12.5px]"
        >
          {shortId(id)}
        </button>
      ))}
    </span>
  );
}

function shortId(id: CommitId): string {
  return id.slice(0, 7);
}

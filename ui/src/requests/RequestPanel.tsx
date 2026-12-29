import { type RefObject, useLayoutEffect, useRef } from 'react';
import { PersonPicture } from '../accounts/PersonPicture';
import { nameOf } from '../accounts/person';
import { SERVICE_NAMES } from '../accounts/services';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import { Revealed } from '../components/Revealed';
import { useNow } from '../components/use-now';
import { FileList } from '../details/FileList';
import type { ChangeRequest } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useActions, useChanges } from '../workspace/context';
import { Checks } from './Checks';
import { type OpenedRequest, signOf } from './opened-request';
import { RequestCommands } from './RequestCommands';
import { Reviews } from './Reviews';

/** Una richiesta di unione: chi propone che cosa, e a che punto è. */
export function RequestPanel(props: { readonly opened: OpenedRequest }) {
  const { opened } = props;
  const { project, listed, details } = opened;
  const { number, isDraft } = listed.request;
  const viewport = useRef<HTMLDivElement>(null);
  const { requests: messages, details: commit } = useMessages();
  const actions = useActions();
  const changes = useChanges();
  const service = SERVICE_NAMES[project.service];

  // biome-ignore lint/correctness/useExhaustiveDependencies: a ogni nuova richiesta si riparte dall'alto
  useLayoutEffect(() => {
    if (viewport.current !== null) {
      viewport.current.scrollTop = 0;
    }
  }, [number]);

  return (
    <div ref={viewport} className="h-full overflow-x-hidden overflow-y-auto">
      {/* Un solo figlio: chi disegna solo le righe visibili ne osserva l'altezza. */}
      <div>
        <div className="flex h-10 items-center gap-0.5 pt-1.5 pr-1.5 pl-4">
          <span className="mr-auto text-muted">
            {signOf(project.service, number)}
            {isDraft === true && `, ${messages.detail.draft}`}
          </span>
          <button type="button" onClick={() => void changes.openRequestPage()} className="tool">
            <Icon name="external" isSmall />
            {messages.detail.open(service)}
          </button>
          <button
            type="button"
            title={messages.detail.close}
            aria-label={messages.detail.close}
            onClick={actions.closeRequest}
            className="tool"
          >
            <Icon name="close" isSmall />
          </button>
        </div>
        <Heading opened={opened} />
        {opened.hasMoved === true && <Moved />}
        {details.kind === 'loading' && (
          <p className="appear-late px-4 pb-4 text-muted">{commit.loading}</p>
        )}
        {details.kind === 'failed' && (
          <div className="p-4">
            <FailureNotice failure={details.failure} />
          </div>
        )}
        {details.kind === 'ready' && (
          <Details opened={opened} request={details.value} viewport={viewport} />
        )}
      </div>
    </div>
  );
}

/** Qui si vede ancora ciò che l'utente stava guardando: passa ai commit nuovi quando vuole. */
function Moved() {
  const { detail } = useMessages().requests;
  const changes = useChanges();
  return (
    <div role="status" className="mx-4 mb-3 grid gap-2 rounded-md border border-line p-2.5">
      <p className="flex gap-1.75">
        <span className="mt-0.5 text-changed">
          <Icon name="warning" />
        </span>
        {detail.hasMoved}
      </p>
      <button
        type="button"
        onClick={() => void changes.showNewerRequest()}
        className="button justify-self-start"
      >
        {detail.showNewer}
      </button>
    </div>
  );
}

function Heading(props: { readonly opened: OpenedRequest }) {
  const { request } = props.opened.listed;
  const { author, createdAt, branch, into, source, title } = request;
  const { requests: messages, dates } = useMessages();
  const now = useNow();
  const name = author === null ? messages.someone : nameOf(author);
  return (
    <div className="px-4 pb-3">
      <h1 className="mt-0.5 mb-2 text-[17px] leading-[1.3] font-[650] wrap-anywhere">{title}</h1>
      <div className="flex items-center gap-2.5">
        <PersonPicture name={name} picture={author?.picture ?? null} />
        <p className="min-w-0 wrap-anywhere">
          <strong className="font-[650]">
            <bdi>{name}</bdi>
          </strong>
          {createdAt !== null && (
            <span className="text-muted" title={dates.full(createdAt)}>
              {` ${dates.elapsed(createdAt, now)}`}
            </span>
          )}
          <br />
          <span className="font-mono text-[12.5px]">
            <Revealed text={branch} />
          </span>
          {source.kind === 'fork' && ` ${messages.detail.from} ${source.project}`}
          {` ${messages.detail.into} `}
          <span className="font-mono text-[12.5px]">
            <Revealed text={into} />
          </span>
        </p>
      </div>
    </div>
  );
}

function Details(props: {
  readonly opened: OpenedRequest;
  readonly request: ChangeRequest;
  readonly viewport: RefObject<HTMLDivElement | null>;
}) {
  const { opened, request, viewport } = props;
  const { service } = opened.project;
  const { requests: messages } = useMessages();
  return (
    <>
      <div className="px-4 pb-2">
        <RequestCommands opened={opened} request={request} />
        {textOf(request.body).map((paragraph, index) => (
          <p
            // biome-ignore lint/suspicious/noArrayIndexKey: i paragrafi non cambiano posto
            key={index}
            className="mb-2.5 whitespace-pre-line wrap-anywhere"
          >
            {paragraph}
          </p>
        ))}
      </div>
      {request.checks.length > 0 && (
        <Checks title={messages.names[service].checks} checks={request.checks} />
      )}
      <Reviews
        reviews={request.reviews}
        canReview={request.isOwn === false}
        hasMoved={opened.hasMoved}
      />
      <Files opened={opened} viewport={viewport} />
      <p className="border-t border-line px-4 py-3 text-muted">
        {messages.detail.comments(request.comments, SERVICE_NAMES[service])}
      </p>
    </>
  );
}

function Files(props: {
  readonly opened: OpenedRequest;
  readonly viewport: RefObject<HTMLDivElement | null>;
}) {
  const { files } = props.opened;
  const { details, requests: messages } = useMessages();
  const changes = useChanges();
  switch (files.kind) {
    case 'loading':
      return (
        <p className="appear-late border-t border-line px-4 py-3 text-muted">
          {messages.detail.readingFiles}
        </p>
      );
    case 'failed':
      return (
        <div className="grid gap-2 border-t border-line p-4">
          <FailureNotice failure={files.failure} />
          <button
            type="button"
            onClick={() => void changes.retryRequest()}
            className="button justify-self-start"
          >
            {messages.list.retry}
          </button>
        </div>
      );
    case 'ready': {
      const { list, lineCounts } = files.value;
      return list.length === 0 ? (
        <p className="border-t border-line px-4 py-3 text-muted">{details.noFiles}</p>
      ) : (
        <FileList
          title={details.changedFiles(list.length)}
          files={list}
          lineCounts={lineCounts}
          viewport={props.viewport}
        />
      );
    }
  }
}

/**
 * Toglie le note di un modello che chi scrive ha lasciato: sul sito non si vedono. Una che non finisce resta.
 *
 * Con un'espressione regolare un testo fatto apposta, pieno di note mai chiuse, fermerebbe la finestra per minuti.
 */
function withoutNotes(body: string): string {
  let text = '';
  let from = 0;
  for (;;) {
    const start = body.indexOf('<!--', from);
    const end = start < 0 ? -1 : body.indexOf('-->', start + 4);
    if (end < 0) {
      return text + body.slice(from);
    }
    text += body.slice(from, start);
    from = end + 3;
  }
}

/** I paragrafi di una descrizione, che resta com'è scritta: solo testo. */
function textOf(body: string): readonly string[] {
  return withoutNotes(body.replaceAll('\r\n', '\n'))
    .split(/\n\s*\n/)
    .map((paragraph) => paragraph.trim())
    .filter((paragraph) => paragraph !== '');
}

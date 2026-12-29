import { type ReactNode, useState } from 'react';
import { useAccounts } from '../accounts/accounts';
import { PersonPicture } from '../accounts/PersonPicture';
import { nameOf } from '../accounts/person';
import { SignInDialog } from '../accounts/SignInDialog';
import { SERVICE_NAMES } from '../accounts/services';
import { Icon } from '../components/Icon';
import type { ChangeRequestSummary, HostingService, ListedRequest } from '../generated/api';
import { useMessages } from '../i18n/language';
import { usePreference } from '../state/use-preference';
import type { Failure } from '../transport/transport';
import { useChanges, useWorkspaceState } from '../workspace/context';
import { CheckMark } from './Mark';
import { type KnownRequests, signOf } from './opened-request';

/** Le richieste di unione aperte, sopra i branch. Non compare se il repository non sta su GitHub o GitLab. */
export function RequestsSection(props: {
  /** Ciò che si cerca fra i riferimenti, in minuscolo. */
  readonly filter: string;
}) {
  const requests = useWorkspaceState((state) => state.requests);
  if (requests.kind === 'loading') {
    return null;
  }
  if (requests.kind === 'failed') {
    return <Unread failure={requests.failure} />;
  }
  switch (requests.value.kind) {
    case 'no_service':
      return null;
    case 'no_account':
      return <Invitation service={requests.value.service} />;
    case 'found':
      return <Requests known={requests.value} filter={props.filter} />;
  }
}

function Section(props: {
  readonly title: string;
  readonly count?: number;
  readonly command?: ReactNode;
  readonly children: ReactNode;
}) {
  const { title, count, command, children } = props;
  const { number } = useMessages();
  const [shown, setShown] = usePreference('requests', ['open', 'closed'], 'open');
  const isOpen = shown === 'open';
  return (
    <section aria-label={title} className="requests">
      <div className="flex items-center pr-1">
        <button
          type="button"
          aria-expanded={isOpen}
          onClick={() => setShown(isOpen === true ? 'closed' : 'open')}
          className="flex h-7 min-w-0 flex-1 items-center gap-1.75 pl-2.5 text-left font-[650]"
        >
          <Icon name={isOpen === true ? 'down' : 'right'} isSmall />
          {title}
          {count !== undefined && <span className="reference-note">{number(count)}</span>}
        </button>
        {command}
      </div>
      {isOpen === true && children}
    </section>
  );
}

/** Per vederle serve un account. */
function Invitation(props: { readonly service: HostingService }) {
  const { service } = props;
  const { requests: messages } = useMessages();
  const [isConnecting, setIsConnecting] = useState(false);
  return (
    <Section title={messages.names[service].many}>
      <p className="requests-note">
        <button type="button" onClick={() => setIsConnecting(true)} className="link">
          {messages.list.connect(SERVICE_NAMES[service])}
        </button>{' '}
        {messages.list.toSeeThem}
      </p>
      {isConnecting === true && (
        <SignInDialog service={service} onClose={() => setIsConnecting(false)} />
      )}
    </Section>
  );
}

function Unread(props: { readonly failure: Failure }) {
  const { failure } = props;
  const { requests: messages, errors, failures } = useMessages();
  const { refresh } = useAccounts();
  const text = failure.kind === 'engine' ? errors[failure.error.code] : failures[failure.kind];
  return (
    <Section title={messages.names.github.many}>
      <p className="requests-note">
        {`${text} `}
        <button type="button" onClick={refresh} className="link">
          {messages.list.retry}
        </button>
      </p>
    </Section>
  );
}

function Requests(props: { readonly known: KnownRequests; readonly filter: string }) {
  const { known, filter } = props;
  const { projects, current, requests, total } = known;
  const { service, place } = current;
  const { requests: messages } = useMessages();
  const changes = useChanges();
  const { one, many } = messages.names[service];
  const found = requests.filter(({ request }) => isAbout(request, filter));
  const create = messages.list.create(one);
  return (
    <Section
      title={many}
      count={total}
      command={
        <button
          type="button"
          title={create}
          aria-label={create}
          onClick={() => void changes.proposeRequest()}
          className="grid size-7 place-items-center rounded-sm hover:bg-selected"
        >
          <Icon name="plus" isSmall />
        </button>
      }
    >
      {projects.length > 1 && (
        <select
          aria-label={messages.list.project}
          value={place.project}
          onChange={(event) => {
            const chosen = projects.find(
              ({ place: { project } }) => project === event.target.value,
            );
            if (chosen !== undefined) {
              void changes.chooseRequestsOf(chosen.place);
            }
          }}
          className="field mr-2.5 mb-1 ml-6.5 h-7 px-1.5"
        >
          {projects.map(({ place: { server, project } }) => (
            <option key={`${server} ${project}`}>{project}</option>
          ))}
        </select>
      )}
      {requests.length === 0 && <p className="requests-note">{messages.list.none}</p>}
      <ul className="requests-list">
        {found.map((listed) => (
          <Row key={listed.request.number} listed={listed} service={service} />
        ))}
      </ul>
      {total > requests.length && filter === '' && (
        <p className="requests-note">
          {messages.list.more(requests.length, total, SERVICE_NAMES[service])}
        </p>
      )}
    </Section>
  );
}

function Row(props: { readonly listed: ListedRequest; readonly service: HostingService }) {
  const { listed, service } = props;
  const { request } = listed;
  const { requests: messages } = useMessages();
  const changes = useChanges();
  const isOpen = useWorkspaceState(
    (state) => state.request?.listed.request.number === request.number,
  );
  const author = request.author === null ? messages.someone : nameOf(request.author);
  return (
    <li>
      <button
        type="button"
        aria-current={isOpen}
        title={messages.list.titleAndAuthor(request.title, author)}
        data-draft={request.isDraft}
        onClick={() => void changes.openRequest(listed)}
      >
        <PersonPicture name={author} picture={request.author?.picture ?? null} size="small" />
        <span className="min-w-0 flex-1 truncate">{request.title}</span>
        {request.isWaitingForMe === true && (
          <span title={messages.list.isWaitingForMe} className="requests-waiting">
            <span className="sr-only">{messages.list.isWaitingForMe}</span>
          </span>
        )}
        {request.checks !== 'none' && (
          <CheckMark
            state={request.checks}
            label={messages.list.checks(messages.checkStates[request.checks])}
          />
        )}
        <span className="reference-note">
          {request.isDraft === true ? messages.list.draft : signOf(service, request.number)}
        </span>
      </button>
    </li>
  );
}

function isAbout(request: ChangeRequestSummary, filter: string): boolean {
  const { number, title, author, branch } = request;
  const people = author === null ? '' : `${author.login} ${author.name ?? ''}`;
  return `${number} ${title} ${people} ${branch}`.toLowerCase().includes(filter);
}

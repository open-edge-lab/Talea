import { useState } from 'react';
import { useAccounts, useKnownAccounts } from '../accounts/accounts';
import { SignInDialog } from '../accounts/SignInDialog';
import { PUBLIC_SERVICES, SERVICE_NAMES, serverName } from '../accounts/services';
import { FailureNotice } from '../components/FailureNotice';
import { useNow } from '../components/use-now';
import type { HostingService } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { OwnProject, OwnProjects } from './use-projects';

/** I propri progetti: un clic ne sceglie uno, senza copiare indirizzi. */
export function ProjectList(props: {
  readonly own: OwnProjects;
  readonly found: readonly OwnProject[];
  readonly chosen: OwnProject | null;
  readonly onChoose: (project: OwnProject | null) => void;
}) {
  const { own, found, chosen, onChoose } = props;
  const { cloning, dates } = useMessages();
  const now = useNow();
  const accounts = useKnownAccounts();
  const { projects: messages } = cloning;
  return (
    <>
      <div role="listbox" aria-label={messages.title} className="own-projects">
        {found.map((project) => (
          <button
            key={project.address}
            type="button"
            role="option"
            aria-selected={project.address === chosen?.address}
            onClick={() => onChoose(project.address === chosen?.address ? null : project)}
          >
            <span className="truncate font-[560]">
              {project.path}
              {project.isPrivate === true && (
                <span className="font-normal text-muted">{` ${messages.private}`}</span>
              )}
            </span>
            <span className="text-muted">
              {project.changedAt !== null && dates.elapsed(project.changedAt, now)}
            </span>
            {(project.description !== '' || accounts.length > 1) && (
              <span className="col-span-2 truncate text-muted">
                {[accounts.length > 1 ? serverName(project.server) : '', project.description]
                  .filter(Boolean)
                  .join(', ')}
              </span>
            )}
          </button>
        ))}
        {found.length === 0 && (
          <p className="px-2.5 py-1.5 text-muted">
            {own.isLoading === true ? messages.loading : messages.none}
          </p>
        )}
      </div>
      {own.failure !== null && <FailureNotice failure={own.failure} />}
      <MissingOrganization />
    </>
  );
}

const GITHUB = 'https://github.com';

/** Su GitHub le organizzazioni nuove bloccano le app che non hanno approvato: i loro progetti privati non compaiono. */
function MissingOrganization() {
  const { transport } = useAccounts();
  const accounts = useKnownAccounts();
  const { projects: messages } = useMessages().cloning;
  if (accounts.every(({ server }) => server !== GITHUB)) {
    return null;
  }
  const page = { kind: 'permissions', server: GITHUB } as const;
  return (
    <p className="text-muted">
      {`${messages.missing} `}
      <button
        type="button"
        onClick={() => void transport.call('page.open', { page })}
        className="link"
      >
        {messages.askApproval}
      </button>
    </p>
  );
}

/** Per chi non ha ancora un account collegato. */
export function ConnectToChoose() {
  const { projects: messages } = useMessages().cloning;
  const [service, setService] = useState<HostingService | null>(null);
  return (
    <p className="text-muted">
      {`${messages.connect} `}
      {PUBLIC_SERVICES.map((known, index) => (
        <span key={known.service}>
          {index > 0 && `${messages.or} `}
          <button type="button" onClick={() => setService(known.service)} className="link">
            {SERVICE_NAMES[known.service]}
          </button>{' '}
        </span>
      ))}
      {messages.toChoose}
      {service !== null && <SignInDialog service={service} onClose={() => setService(null)} />}
    </p>
  );
}

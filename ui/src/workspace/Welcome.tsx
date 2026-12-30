import { useCallback } from 'react';
import { AccountButton } from '../accounts/AccountButton';
import { CloneButton } from '../cloning/CloneButton';
import { FailureNotice } from '../components/FailureNotice';
import { OpenRepositoryForm } from '../components/OpenRepositoryForm';
import { RecentRepositories } from '../components/RecentRepositories';
import type { AppInfo } from '../generated/api';
import { useMessages } from '../i18n/language';
import { SettingsButton } from '../settings/SettingsButton';
import { useLoaded } from '../state/use-loaded';
import type { Transport } from '../transport/transport';
import type { RepositoryOpener } from './RepositoryMenu';

/** Prima schermata: nessun repository aperto. */
export function Welcome(props: {
  readonly transport: Transport;
  readonly opener: RepositoryOpener;
}) {
  const { transport, opener } = props;
  const messages = useMessages();
  const load = useCallback(() => transport.call('app.info', {}), [transport]);
  const info = useLoaded(load, { subject: transport, version: 0 });
  return (
    <main className="mx-auto flex max-w-2xl flex-col gap-7 px-6 pt-[14vh]">
      <header className="flex items-center gap-3.5">
        <img src="/talea.svg" alt="" className="size-11" />
        <div>
          <h1 className="text-xl leading-tight font-[650]">Talea</h1>
          <p className="text-muted">{messages.tagline}</p>
        </div>
        <div className="ml-auto flex items-center gap-3">
          {info.kind === 'ready' && <Versions info={info.value} />}
          <AccountButton />
          <SettingsButton />
        </div>
      </header>
      {info.kind === 'failed' && <FailureNotice failure={info.failure} />}
      {info.kind === 'ready' && <GitNotice info={info.value} />}
      <OpenRepositoryForm
        shell={opener.shell}
        opening={opener.opening}
        onOpen={(path) => void opener.open(path)}
      />
      <CloneButton transport={transport} opener={opener} />
      <RecentRepositories
        transport={transport}
        current={null}
        onOpen={(path) => void opener.open(path)}
      />
    </main>
  );
}

function Versions(props: { readonly info: AppInfo }) {
  const messages = useMessages();
  const { version, git } = props.info;
  return (
    <p className="text-right text-xs text-muted">
      {version}
      {git.kind === 'available' && (
        <>
          <br />
          {messages.git.version(git.version)}
        </>
      )}
    </p>
  );
}

function GitNotice(props: { readonly info: AppInfo }) {
  const messages = useMessages();
  const { git } = props.info;
  if (git.kind === 'unavailable') {
    return (
      <p role="alert" className="notice notice-error">
        {messages.errors[git.code]}
      </p>
    );
  }
  return (
    git.danger !== null && (
      <p className="notice notice-warning">{messages.git.danger[git.danger](git.version)}</p>
    )
  );
}

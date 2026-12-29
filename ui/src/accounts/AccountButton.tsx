import { useState } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import { Popup } from '../components/Popup';
import type { ConnectedAccount, HostingService } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { Failure } from '../transport/transport';
import { useAccounts, useKnownAccounts } from './accounts';
import { PersonPicture } from './PersonPicture';
import { nameOf } from './person';
import { SignInDialog } from './SignInDialog';
import { PUBLIC_SERVICES, SERVICE_NAMES, serverName } from './services';
import { TokenDialog } from './TokenDialog';

/** Modo di collegare un account che l'utente ha scelto. */
type Connecting =
  | { readonly kind: 'code'; readonly service: HostingService }
  | { readonly kind: 'token'; readonly server: string };

/** Gli account collegati, e come collegarne altri. */
export function AccountButton() {
  const { accounts: messages } = useMessages();
  const accounts = useKnownAccounts();
  const [connecting, setConnecting] = useState<Connecting | null>(null);
  const [first] = accounts;
  const close = () => setConnecting(null);
  return (
    <>
      <Popup
        title={first === undefined ? messages.none : messages.title}
        label={
          first === undefined ? (
            <Icon name="person" />
          ) : (
            <PersonPicture name={nameOf(first.person)} picture={first.person.picture} />
          )
        }
        className="tool"
        panelClassName="right-0 grid w-88 gap-1 p-2"
      >
        {(closePopup) => (
          <AccountList
            onConnect={(next) => {
              closePopup();
              setConnecting(next);
            }}
          />
        )}
      </Popup>
      {connecting?.kind === 'code' && <SignInDialog service={connecting.service} onClose={close} />}
      {connecting?.kind === 'token' && <TokenDialog server={connecting.server} onClose={close} />}
    </>
  );
}

/** Il contenuto del riquadro. */
function AccountList({ onConnect }: { readonly onConnect: (connecting: Connecting) => void }) {
  const { accounts: messages } = useMessages();
  const { list } = useAccounts();
  const accounts = useKnownAccounts();
  // Quello che si è appena scollegato, finché il riquadro resta aperto.
  const [forgotten, setForgotten] = useState<ConnectedAccount | null>(null);
  return (
    <>
      {list.kind === 'failed' && <FailureNotice failure={list.failure} />}
      {forgotten !== null && <Forgotten account={forgotten} />}
      {accounts.map((account) => (
        <AccountRow
          key={account.server}
          account={account}
          onConnect={onConnect}
          onDisconnected={() => setForgotten(account)}
        />
      ))}
      {accounts.length === 0 && forgotten === null && (
        <p className="px-2 py-1 text-muted">{messages.none}</p>
      )}
      {PUBLIC_SERVICES.filter(({ server }) =>
        accounts.every((account) => account.server !== server),
      ).map(({ service }) => (
        <button
          key={service}
          type="button"
          onClick={() => onConnect({ kind: 'code', service })}
          className="tool"
        >
          {messages.connect(SERVICE_NAMES[service])}
        </button>
      ))}
      <button
        type="button"
        onClick={() => onConnect({ kind: 'token', server: '' })}
        className="tool"
      >
        {messages.withToken}
      </button>
    </>
  );
}

/** Dice che cosa resta sul servizio di un account appena scollegato, e apre la pagina per toglierlo. */
function Forgotten({ account }: { readonly account: ConnectedAccount }) {
  const { accounts: messages } = useMessages();
  const { transport } = useAccounts();
  const [failure, setFailure] = useState<Failure | null>(null);
  const { server } = account;
  const service = serverName(server);
  const openPermissions = async () => {
    const opened = await transport.call('page.open', { page: { kind: 'permissions', server } });
    setFailure(opened.ok === true ? null : opened.failure);
  };
  return (
    <div role="status" className="grid gap-1.5 px-2 py-1.5">
      <p>{messages.forgotten(service)}</p>
      {isPublic(server) === true && (
        <button
          type="button"
          onClick={() => void openPermissions()}
          className="button justify-self-start"
        >
          {messages.permissions(service)}
        </button>
      )}
      {failure !== null && <FailureNotice failure={failure} />}
    </div>
  );
}

/** Vero per i server che conoscono Talea: altrove si entra con un token personale. */
function isPublic(server: string): boolean {
  return PUBLIC_SERVICES.some((known) => known.server === server);
}

function AccountRow(props: {
  readonly account: ConnectedAccount;
  readonly onConnect: (connecting: Connecting) => void;
  readonly onDisconnected: () => void;
}) {
  const { account, onConnect, onDisconnected } = props;
  const { accounts: messages } = useMessages();
  const { disconnect } = useAccounts();
  const [failure, setFailure] = useState<Failure | null>(null);
  const { person, server, service, state } = account;
  return (
    <div className="grid gap-1 px-2 py-1.5">
      <div className="flex items-center gap-2.5">
        <PersonPicture name={nameOf(person)} picture={person.picture} size="large" />
        <div className="min-w-0 flex-1">
          <p className="truncate font-[650]">{nameOf(person)}</p>
          <p className="truncate text-muted">{`${person.login}, ${serverName(server)}`}</p>
        </div>
        <button
          type="button"
          title={messages.disconnectFrom(person.login, serverName(server))}
          onClick={async () => {
            const refused = await disconnect(server);
            setFailure(refused);
            if (refused === null) {
              onDisconnected();
            }
          }}
          className="tool text-removed"
        >
          {messages.disconnect}
        </button>
      </div>
      {state !== 'valid' && <p className="text-muted">{messages.states[state]}</p>}
      {state === 'not_accepted' && (
        <button
          type="button"
          onClick={() =>
            onConnect(
              isPublic(server) === true ? { kind: 'code', service } : { kind: 'token', server },
            )
          }
          className="button justify-self-start"
        >
          {messages.connectAgain}
        </button>
      )}
      {failure !== null && <FailureNotice failure={failure} />}
    </div>
  );
}

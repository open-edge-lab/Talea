import { type FormEvent, useState } from 'react';
import { Dialog } from '../components/Dialog';
import { FailureNotice } from '../components/FailureNotice';
import type { ConnectedAccount } from '../generated/api';
import { useMessages } from '../i18n/language';
import { Field, textOf } from '../questions/NameField';
import type { Failure } from '../transport/transport';
import { useAccounts } from './accounts';
import { isServerAddress, serviceAt } from './services';

/** Collega un account con un token creato a mano, dove un codice non basta. */
export function TokenDialog(props: {
  /** Server già scelto, se l'account c'era e non vale più. */
  readonly server: string;
  readonly onClose: (account: ConnectedAccount | null) => void;
}) {
  const { onClose } = props;
  const { transport, refresh } = useAccounts();
  const { token: messages } = useMessages().accounts;
  const [server, setServer] = useState(props.server);
  const [isRunning, setIsRunning] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);
  const isInvalid = server.trim() !== '' && isServerAddress(server) === false;

  const connect = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const token = textOf(new FormData(event.currentTarget), 'token');
    setIsRunning(true);
    const service = serviceAt(server);
    const address = server.trim();
    const input = { service, server: address, token };
    const result = await transport.call('account.connect_with_token', input);
    setIsRunning(false);
    if (result.ok === false) {
      setFailure(result.failure);
      return;
    }
    refresh();
    onClose(result.value);
  };

  return (
    <Dialog title={messages.title} onClose={() => onClose(null)}>
      <form onSubmit={(event) => void connect(event)} className="grid gap-3">
        <p>{messages.explanation}</p>
        <Field label={messages.server}>
          <input
            name="server"
            value={server}
            onChange={(event) => setServer(event.target.value)}
            ref={(input) => input?.setCustomValidity(isInvalid === true ? messages.invalid : '')}
            required
            placeholder={messages.serverExample}
            aria-invalid={isInvalid}
            autoComplete="off"
            spellCheck={false}
            className="field"
          />
          {isInvalid === true && <span className="text-removed">{messages.invalid}</span>}
        </Field>
        <Field label={messages.token}>
          <input
            name="token"
            type="password"
            required
            autoComplete="off"
            spellCheck={false}
            className="field"
          />
        </Field>
        <p className="text-muted">{messages.hint}</p>
        {failure !== null && <FailureNotice failure={failure} />}
        <div className="mt-1.5 flex justify-end gap-2">
          <button type="button" onClick={() => onClose(null)} className="button">
            {messages.no}
          </button>
          <button type="submit" disabled={isRunning} className="button button-primary">
            {messages.yes}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

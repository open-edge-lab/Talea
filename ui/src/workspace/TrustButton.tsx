import { useState } from 'react';
import { FailureNotice } from '../components/FailureNotice';
import type { FilterCommand } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { Failure } from '../transport/transport';
import { useActions } from './context';

/** Dà fiducia al repository aperto, per i comandi che l'utente ha davanti. */
export function TrustButton(props: { readonly commands: readonly FilterCommand[] }) {
  const { trust: messages } = useMessages();
  const actions = useActions();
  return <Command label={messages.trust} run={() => actions.trust(props.commands)} />;
}

export function DistrustButton() {
  const { trust: messages } = useMessages();
  const actions = useActions();
  return <Command label={messages.distrust} run={actions.distrust} />;
}

/** Pulsante che spiega perché il suo comando non è riuscito. */
function Command(props: { readonly label: string; readonly run: () => Promise<Failure | null> }) {
  const [failure, setFailure] = useState<Failure | null>(null);
  const run = async () => setFailure(await props.run());
  return (
    <>
      <button type="button" onClick={() => void run()} className="button">
        {props.label}
      </button>
      {failure !== null && <FailureNotice failure={failure} />}
    </>
  );
}

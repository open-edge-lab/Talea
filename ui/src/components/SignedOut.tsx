import { useMessages } from '../i18n/language';
import type { Failure } from '../transport/transport';
import { FailureNotice } from './FailureNotice';

const OPEN_COMMAND = 'talea open';

/** Spiega come ottenere un nuovo link di accesso dal browser. */
export function SignedOut(props: { readonly failure: Failure | null }) {
  const messages = useMessages();
  return (
    <section className="flex flex-col gap-3">
      <h1 className="text-lg font-semibold">{messages.signedOut.title}</h1>
      <p className="text-sm">{messages.signedOut.instructions(OPEN_COMMAND)}</p>
      <code className="self-start rounded-md border border-line bg-field px-3 py-2 text-sm">
        {OPEN_COMMAND}
      </code>
      {props.failure !== null && <FailureNotice failure={props.failure} />}
    </section>
  );
}

import { useMessages } from '../i18n/language';
import type { Failure } from '../transport/transport';
import { FailureNotice } from './FailureNotice';

const OPEN_COMMAND = 'talea open';

/** Spiega come ottenere un nuovo link di accesso dal browser. */
export function SignedOut(props: { readonly failure: Failure | null }) {
  const messages = useMessages();
  return (
    <main className="mx-auto flex max-w-2xl flex-col gap-3 px-6 pt-[16vh]">
      <h1 className="text-xl font-[650]">{messages.signedOut.title}</h1>
      <p>{messages.signedOut.instructions(OPEN_COMMAND)}</p>
      <code className="self-start rounded-[5px] border border-line bg-field px-3 py-2">
        {OPEN_COMMAND}
      </code>
      {props.failure !== null && <FailureNotice failure={props.failure} />}
    </main>
  );
}

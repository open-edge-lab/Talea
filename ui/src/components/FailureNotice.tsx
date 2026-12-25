import { assertNever } from '../assert-never';
import { useMessages } from '../i18n/language';
import type { Messages } from '../i18n/messages';
import type { Failure } from '../transport/transport';

/** Spiega un fallimento all'utente, con i dettagli tecnici a richiesta. */
export function FailureNotice(props: { readonly failure: Failure }) {
  const messages = useMessages();
  const { summary, details } = explain(props.failure, messages);
  return (
    <div role="alert" className="rounded-md border border-danger/40 bg-danger/10 p-3 text-sm">
      <p>{summary}</p>
      <details className="mt-2 text-muted">
        <summary className="cursor-pointer">{messages.technicalDetails}</summary>
        <pre className="mt-1 font-mono text-xs break-words whitespace-pre-wrap">{details}</pre>
      </details>
    </div>
  );
}

function explain(failure: Failure, messages: Messages): { summary: string; details: string } {
  switch (failure.kind) {
    case 'engine': {
      const { code, detail, requestId } = failure.error;
      return {
        summary: messages.errors[code],
        details: `${detail}\n${messages.requestId(requestId)}`,
      };
    }
    case 'unreachable':
    case 'unexpected_answer':
      return { summary: messages.failures[failure.kind], details: failure.detail };
    default:
      return assertNever(failure);
  }
}

import { useMessages } from '../i18n/language';

/** Un hook ha rifiutato un commit. Ciò che ha scritto di solito spiega perché. */
export function HookRefusal(props: { readonly output: string }) {
  const { commit: messages } = useMessages().changing;
  const { output } = props;
  return (
    <div role="alert" className="notice notice-error">
      <p>{output === '' ? messages.refusedInSilence : messages.refused}</p>
      {output !== '' && (
        <pre className="mt-2 max-h-60 overflow-auto font-mono text-xs whitespace-pre-wrap">
          {output}
        </pre>
      )}
    </div>
  );
}

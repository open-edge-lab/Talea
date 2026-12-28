/** Qualcuno non ha permesso ciò che si voleva fare. Ciò che ha scritto di solito spiega perché. */
export function Refusal(props: { readonly summary: string; readonly output: string }) {
  const { summary, output } = props;
  return (
    <div role="alert" className="notice notice-error">
      <p>{summary}</p>
      {output !== '' && (
        <pre className="mt-2 max-h-60 overflow-auto font-mono text-xs whitespace-pre-wrap">
          {output}
        </pre>
      )}
    </div>
  );
}

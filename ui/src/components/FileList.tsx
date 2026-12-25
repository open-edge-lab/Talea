import { useId } from 'react';

/** Riga di un elenco di file: percorso, stato e nota facoltativa. */
export interface FileRow {
  readonly path: string;
  readonly label: string;
  readonly note: string | null;
}

/** Elenco di file con titolo e conteggio; non appare se è vuoto. */
export function FileList(props: { readonly title: string; readonly rows: readonly FileRow[] }) {
  const titleId = useId();
  if (props.rows.length === 0) {
    return null;
  }
  return (
    <section aria-labelledby={titleId}>
      <h3 id={titleId} className="mb-1 text-sm font-medium">
        {props.title} <span className="text-muted">{props.rows.length}</span>
      </h3>
      <ul className="divide-y divide-line rounded-md border border-line text-sm">
        {props.rows.map((row) => (
          <li key={row.path} className="flex items-baseline gap-3 px-3 py-1.5">
            <span className="min-w-0 flex-1 font-mono break-all">
              {row.path}
              {row.note !== null && <span className="text-muted"> ({row.note})</span>}
            </span>
            <span className="shrink-0 text-muted">{row.label}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

import type { CommitSummary } from '../generated/api';
import { useMessages } from '../i18n/language';

/** Commit di cui l'utente deve sapere prima di decidere. */
export function CommitList(props: {
  readonly commits: readonly CommitSummary[];
  /** Quanti sono in tutto: l'elenco può contenere solo i più recenti. */
  readonly total?: number;
}) {
  const { commits, total = commits.length } = props;
  const { andOthers } = useMessages().sending.questions;
  const others = total - commits.length;
  return (
    <ul className="max-h-48 overflow-auto rounded-[5px] bg-panel py-1">
      {commits.map(({ commit, subject, author }) => (
        <li key={commit} className="flex gap-3 px-2.5 py-0.75">
          <span className="min-w-0 grow truncate" title={subject}>
            {subject}
          </span>
          <span className="shrink-0 text-muted">{author}</span>
        </li>
      ))}
      {others > 0 && <li className="px-2.5 py-0.75 text-muted">{andOthers(others)}</li>}
    </ul>
  );
}

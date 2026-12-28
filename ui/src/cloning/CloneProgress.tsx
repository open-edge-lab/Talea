import type { Transfer } from '../generated/api';
import { useMessages } from '../i18n/language';

/** A che punto è un clone. Manca finché il server non risponde. */
export function CloneProgress(props: { readonly transfer: Transfer | null }) {
  const { transfer } = props;
  const { cloning, bytes } = useMessages();
  const phase = transfer === null ? cloning.connecting : cloning.progress[transfer.phase];
  const percent = transfer?.percent ?? null;
  const received = transfer?.bytes ?? null;
  const amounts = [
    percent === null ? null : `${percent}%`,
    received === null ? null : bytes(received),
  ].filter((amount) => amount !== null);
  return (
    <div className="grid gap-1.5">
      <progress
        max={100}
        // Senza un valore la barra dice solo che si sta lavorando.
        value={percent ?? undefined}
        aria-label={phase}
        className="progress"
      />
      <p role="status" className="text-muted">
        {[phase, ...amounts].join(', ')}
      </p>
    </div>
  );
}

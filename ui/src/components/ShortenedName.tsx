/** Caratteri, barra compresa, da cui una cartella è sempre più lunga di come si vede accorciata. */
const LONG_FOLDER = 6;

/**
 * Nome con cartelle: se manca spazio si accorciano quelle, perché conta di più la fine.
 *
 * Resta comunque il posto per una lettera e i puntini: senza, `feature/drip` diventerebbe `fdrip`, che
 * sembra un altro nome. Una cartella corta si legge per intero.
 */
export function ShortenedName(props: {
  readonly name: string;
  /** Vero se le cartelle devono risaltare meno del resto. */
  readonly isFolderMuted?: boolean;
}) {
  const { name, isFolderMuted } = props;
  const start = name.lastIndexOf('/') + 1;
  const isLong = start >= LONG_FOLDER;
  const folder = isLong === true ? 'min-w-[1.8em] truncate' : 'shrink-0';
  const color = isFolderMuted === true ? 'text-muted' : '';
  const rest = isLong === true ? 'max-w-[calc(100%-1.8em)] shrink-0' : 'min-w-0';
  return (
    <span className="flex min-w-0">
      {start > 0 && <span className={`${folder} ${color}`}>{name.slice(0, start)}</span>}
      <span className={`${rest} truncate`}>{name.slice(start)}</span>
    </span>
  );
}

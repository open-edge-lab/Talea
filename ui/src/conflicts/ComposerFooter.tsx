import { useMessages } from '../i18n/language';

/** Che cosa manca per salvare, e il pulsante per farlo. */
export function ComposerFooter(props: {
  /** Scontri ancora da decidere. */
  readonly undecided: number;
  /** Caratteri scritti a mano che nel file non si possono salvare. */
  readonly unwritable: readonly string[];
  readonly isSaving: boolean;
  /** `null` se non si può ancora. */
  readonly onSave: (() => void) | null;
}) {
  const { undecided, unwritable, isSaving, onSave } = props;
  const { conflictEditor: messages } = useMessages();
  return (
    <footer className="flex shrink-0 flex-wrap items-center justify-between gap-x-3 gap-y-1.5 border-t border-line py-2 pr-2.5 pl-4">
      <p
        role="status"
        className={unwritable.length > 0 ? 'flex-1 basis-60 text-changed' : 'flex-1 basis-60'}
      >
        {unwritable.length > 0
          ? messages.unwritable(unwritable.join(' '))
          : messages.left(undecided)}
      </p>
      <button
        type="button"
        className="button button-primary"
        title={messages.saveHint}
        disabled={onSave === null}
        onClick={() => onSave?.()}
      >
        {isSaving === true ? messages.saving : messages.save}
      </button>
    </footer>
  );
}

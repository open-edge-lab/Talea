import type { LineEnding } from '../generated/api';
import { useMessages } from '../i18n/language';

/** Che cosa manca per salvare, e il pulsante per farlo. */
export function ComposerFooter(props: {
  /** Scontri ancora da decidere. */
  readonly undecided: number;
  /** Caratteri scritti a mano che nel file non si possono salvare. */
  readonly unwritable: readonly string[];
  readonly isSaving: boolean;
  /** Se le righe vanno a capo in due modi, fa in modo che ne resti uno. `null` se è già così. */
  readonly onUnify: ((ending: LineEnding) => void) | null;
  /** `null` se non si può ancora. */
  readonly onSave: (() => void) | null;
}) {
  const { undecided, unwritable, isSaving, onUnify, onSave } = props;
  const { conflictEditor: messages } = useMessages();
  return (
    <footer className="flex shrink-0 flex-wrap items-center justify-between gap-x-3 gap-y-1.5 border-t border-line py-2 pr-2.5 pl-4">
      <div className="grid flex-1 basis-60 gap-0.5">
        <p role="status" className={unwritable.length > 0 ? 'text-changed' : undefined}>
          {unwritable.length > 0
            ? messages.unwritable(unwritable.join(' '))
            : messages.left(undecided)}
        </p>
        {onUnify !== null && (
          <p className="flex flex-wrap gap-x-2.5 text-changed">
            {messages.mixedEndings}
            {(['lf', 'crlf'] as const).map((ending) => (
              <button key={ending} type="button" className="link" onClick={() => onUnify(ending)}>
                {messages.onlyEnding(ending.toUpperCase())}
              </button>
            ))}
          </p>
        )}
      </div>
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

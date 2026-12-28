import {
  type FormEvent,
  type ReactNode,
  useContext,
  useEffect,
  useId,
  useRef,
  useState,
} from 'react';
import { FailureNotice } from '../components/FailureNotice';
import { useMessages } from '../i18n/language';
import type { Failure } from '../transport/transport';
import { LateRefusal } from './late-refusal';

/**
 * Domanda in primo piano, che blocca il resto finché non ha una risposta.
 *
 * I due pulsanti dicono che cosa succede e che cosa resta com'è: mai solo "OK" e "Annulla", anche perché
 * qui Annulla vuol dire tornare indietro.
 */
export function QuestionForm(props: {
  readonly title: string;
  readonly yes: string;
  readonly no: string;
  readonly isDangerous?: boolean;
  /** Vero se ciò che succede accettando non si può annullare: Invio, premuto per altro, allora rinuncia. */
  readonly isFinal?: boolean;
  /** Falso se non c'è nulla fra cui scegliere: resta solo da chiudere. */
  readonly canConfirm?: boolean;
  /**
   * Fa ciò che è stato deciso, con i valori dei campi. Un fallimento lascia aperta la domanda. Se manca,
   * basta il sì.
   */
  readonly onConfirm?: (form: FormData) => Promise<Failure | null>;
  readonly onClose: (isDone: boolean) => void;
  readonly children: ReactNode;
}) {
  const { title, yes, no, isDangerous, isFinal, canConfirm = true } = props;
  const { onConfirm, onClose, children } = props;
  const { notices } = useMessages().changing;
  const report = useContext(LateRefusal);
  const dialog = useRef<HTMLDialogElement>(null);
  const start = useRef<HTMLButtonElement>(null);
  const titleId = useId();
  const [isRunning, setIsRunning] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);

  useEffect(() => {
    dialog.current?.showModal();
    // Prima ciò che va scritto; se non c'è nulla, il pulsante a cui risponde Invio.
    const field = dialog.current?.querySelector<HTMLInputElement>('input:not([type="checkbox"])');
    (field ?? start.current)?.focus();
    field?.select();
  }, []);

  const submit = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const form = new FormData(event.currentTarget);
    setIsRunning(true);
    const refused = (await onConfirm?.(form)) ?? null;
    if (refused !== null && dialog.current !== null) {
      setFailure(refused);
      setIsRunning(false);
      return;
    }
    if (refused !== null) {
      // Questa non c'è più: un'altra domanda ne ha preso il posto. Il motivo si deve leggere lo stesso.
      report(refused);
    }
    onClose(refused === null);
  };

  return (
    <dialog
      ref={dialog}
      aria-labelledby={titleId}
      onClose={() => onClose(false)}
      // I tasti della schermata sotto non valgono finché non c'è una risposta.
      onKeyDown={(event) => event.stopPropagation()}
      className="question"
    >
      <form onSubmit={(event) => void submit(event)} className="grid gap-3">
        <h2 id={titleId} className="text-[16.5px] leading-[1.3] font-[650] wrap-anywhere">
          {title}
        </h2>
        {children}
        {failure !== null && <FailureNotice failure={failure} />}
        <div className="mt-1.5 flex items-center justify-end gap-2">
          {isRunning === true && (
            <span className="appear-late mr-auto text-muted">{notices.busy}</span>
          )}
          <button
            ref={isFinal === true ? start : undefined}
            type="button"
            onClick={() => onClose(false)}
            className="button"
          >
            {no}
          </button>
          {canConfirm === true && (
            <button
              ref={isFinal === true ? undefined : start}
              type="submit"
              disabled={isRunning}
              className={isDangerous === true ? 'button button-danger' : 'button button-primary'}
            >
              {yes}
            </button>
          )}
        </div>
      </form>
    </dialog>
  );
}

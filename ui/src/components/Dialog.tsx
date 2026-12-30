import { type ReactNode, useEffect, useId, useRef } from 'react';

/** Riquadro in primo piano con un titolo: il resto aspetta. Si chiude con Esc, e può stare dentro un altro. */
export function Dialog(props: {
  readonly title: string;
  readonly onClose: () => void;
  readonly children: ReactNode;
}) {
  const { title, onClose, children } = props;
  const titleId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog
      ref={dialog}
      aria-labelledby={titleId}
      onClose={(event) => {
        // Vale solo per questo, e non per quello in cui si trova.
        event.stopPropagation();
        onClose();
      }}
      onCancel={(event) => event.stopPropagation()}
      // I tasti della schermata sotto non valgono finché è aperto.
      onKeyDown={(event) => event.stopPropagation()}
      className="question"
    >
      <div className="grid gap-3">
        <h2 id={titleId} className="text-[16.5px] leading-[1.3] font-[650]">
          {title}
        </h2>
        {children}
      </div>
    </dialog>
  );
}

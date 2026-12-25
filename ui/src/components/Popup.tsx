import { type ReactNode, useEffect, useRef, useState } from 'react';

/**
 * Pulsante che apre un riquadro sotto di sé.
 *
 * Si chiude con Esc, con un clic altrove o quando lo decide il contenuto.
 */
export function Popup(props: {
  readonly label: ReactNode;
  /** Descrizione del pulsante, se il testo non basta. */
  readonly title: string;
  readonly className: string;
  readonly panelClassName: string;
  readonly children: (close: () => void) => ReactNode;
}) {
  const [isOpen, setIsOpen] = useState(false);
  const container = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (isOpen === false) {
      return;
    }
    const closeOutside = (event: PointerEvent) => {
      if (event.target instanceof Node && container.current?.contains(event.target) === false) {
        setIsOpen(false);
      }
    };
    document.addEventListener('pointerdown', closeOutside);
    return () => document.removeEventListener('pointerdown', closeOutside);
  }, [isOpen]);

  const close = () => {
    setIsOpen(false);
    button.current?.focus();
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: raccoglie solo Esc dai controlli al suo interno
    <div
      ref={container}
      className="relative flex"
      onKeyDown={(event) => {
        if (event.key === 'Escape' && isOpen === true) {
          event.stopPropagation();
          close();
        }
      }}
    >
      <button
        ref={button}
        type="button"
        title={props.title}
        aria-expanded={isOpen}
        onClick={() => setIsOpen(!isOpen)}
        className={props.className}
      >
        {props.label}
      </button>
      {isOpen === true && (
        <div className={`popup ${props.panelClassName}`}>{props.children(close)}</div>
      )}
    </div>
  );
}

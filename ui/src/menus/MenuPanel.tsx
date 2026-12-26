import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { MenuEntries } from './menu-subject';

/** Distanza minima dai bordi della finestra. */
const MARGIN = 8;
const STEPS: Readonly<Record<string, number>> = { ArrowDown: 1, ArrowUp: -1 };

/** Menu vicino al puntatore. Si chiude con Esc, con un clic altrove o scegliendo una voce. */
export function MenuPanel(props: {
  readonly title: string;
  readonly entries: MenuEntries;
  readonly x: number;
  readonly y: number;
  readonly onClose: () => void;
}) {
  const { title, entries, x, y, onClose } = props;
  const menu = useRef<HTMLDivElement>(null);
  const [place, setPlace] = useState({ left: x, top: y });

  useLayoutEffect(() => {
    if (menu.current === null) {
      return;
    }
    const { width, height } = menu.current.getBoundingClientRect();
    const keepInside = (wanted: number, size: number, available: number) =>
      Math.max(MARGIN, Math.min(wanted, available - size - MARGIN));
    setPlace({
      left: keepInside(x, width, window.innerWidth),
      top: keepInside(y, height, window.innerHeight),
    });
    // Alla chiusura la tastiera torna dov'era.
    const previous = document.activeElement;
    menu.current.querySelector<HTMLElement>('[role="menuitem"]')?.focus();
    return () => {
      if (previous instanceof HTMLElement) {
        previous.focus({ preventScroll: true });
      }
    };
  }, [x, y]);

  useEffect(() => {
    const closeOutside = (event: PointerEvent) => {
      if (event.target instanceof Node && menu.current?.contains(event.target) === false) {
        onClose();
      }
    };
    document.addEventListener('pointerdown', closeOutside);
    return () => document.removeEventListener('pointerdown', closeOutside);
  }, [onClose]);

  const followKeys = (event: KeyboardEvent) => {
    // I tasti della schermata non valgono finché il menu è aperto.
    event.stopPropagation();
    if (event.key === 'Escape' || event.key === 'Tab') {
      event.preventDefault();
      onClose();
    }
    const step = STEPS[event.key];
    if (step !== undefined) {
      event.preventDefault();
      const items = menu.current?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [];
      const all = [...items];
      const current = all.findIndex((item) => item.matches(':focus'));
      all[(current + step + all.length) % all.length]?.focus();
    }
  };

  return (
    <div
      ref={menu}
      role="menu"
      tabIndex={-1}
      aria-label={title}
      onKeyDown={followKeys}
      onContextMenu={(event) => event.preventDefault()}
      className="menu"
      style={place}
    >
      <p className="truncate px-2.5 pt-1.25 pb-1.75 text-muted">{title}</p>
      {entries.map((entry, index) =>
        entry === null ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: le voci di un menu aperto non cambiano
          <hr key={index} className="mx-1 my-1.25 border-line" />
        ) : (
          <button
            key={entry.label}
            type="button"
            role="menuitem"
            data-dangerous={entry.isDangerous}
            onClick={() => {
              onClose();
              entry.run();
            }}
          >
            <span>{entry.label}</span>
            {entry.detail !== undefined && (
              <span className="text-[12.5px] text-muted">{entry.detail}</span>
            )}
          </button>
        ),
      )}
    </div>
  );
}

import { useCallback, useRef, useState } from 'react';
import { Icon } from '../components/Icon';
import { MenuPanel } from '../menus/MenuPanel';
import type { MenuEntries } from '../menus/menu-subject';

/** Distanza fra il pulsante e il suo menu. */
const GAP = 4;

/** Freccia accanto a un pulsante, con gli altri modi di fare la stessa cosa. */
export function MoreWays(props: { readonly title: string; readonly entries: MenuEntries }) {
  const { title, entries } = props;
  const button = useRef<HTMLButtonElement>(null);
  const wasOpen = useRef(false);
  const [place, setPlace] = useState<{ readonly x: number; readonly y: number } | null>(null);
  const close = useCallback(() => setPlace(null), []);
  const open = () => {
    const { left = 0, bottom = 0 } = button.current?.parentElement?.getBoundingClientRect() ?? {};
    setPlace({ x: left, y: bottom + GAP });
  };
  return (
    <>
      <button
        ref={button}
        type="button"
        title={title}
        aria-label={title}
        aria-haspopup="menu"
        aria-expanded={place !== null}
        // Premendo, un menu aperto si chiude già da sé: il clic non deve riaprirlo.
        onPointerDown={() => {
          wasOpen.current = place !== null;
        }}
        onClick={() => {
          if (wasOpen.current === false) {
            open();
          }
          wasOpen.current = false;
        }}
        className="tool px-1"
      >
        <Icon name="down" isSmall />
      </button>
      {place !== null && <MenuPanel title={title} entries={entries} {...place} onClose={close} />}
    </>
  );
}

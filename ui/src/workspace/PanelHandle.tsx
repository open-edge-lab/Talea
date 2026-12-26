import type { KeyboardEvent, PointerEvent } from 'react';

/** Per ogni lato, fra quali misure si può scegliere e quali tasti le cambiano. */
const SIDES = {
  left: { smallest: 180, largest: 560, grow: 'ArrowRight', shrink: 'ArrowLeft', sign: 1 },
  right: { smallest: 180, largest: 560, grow: 'ArrowLeft', shrink: 'ArrowRight', sign: -1 },
  bottom: { smallest: 100, largest: 700, grow: 'ArrowUp', shrink: 'ArrowDown', sign: -1 },
} as const;
const KEY_STEP = 16;

/** Bordo di un pannello, da trascinare o spostare con le frecce. */
export function PanelHandle(props: {
  readonly label: string;
  /** Larghezza del pannello o, se sta in basso, altezza. */
  readonly size: number;
  /** Lato su cui sta il pannello da allargare. */
  readonly side: keyof typeof SIDES;
  readonly onResize: (size: number) => void;
}) {
  const { size, side, onResize } = props;
  const { smallest, largest, grow, shrink, sign } = SIDES[side];
  const resize = (next: number) => onResize(Math.min(largest, Math.max(smallest, next)));
  const position = (event: { readonly clientX: number; readonly clientY: number }) =>
    side === 'bottom' ? event.clientY : event.clientX;

  const startDragging = (event: PointerEvent<HTMLHRElement>) => {
    const { currentTarget: handle, pointerId } = event;
    const start = position(event);
    const follow = (moved: globalThis.PointerEvent) =>
      resize(size + (position(moved) - start) * sign);
    handle.setPointerCapture(pointerId);
    handle.addEventListener('pointermove', follow);
    handle.addEventListener(
      'lostpointercapture',
      () => handle.removeEventListener('pointermove', follow),
      { once: true },
    );
  };

  const moveWithKeys = ({ key }: KeyboardEvent) => {
    if (key === grow || key === shrink) {
      resize(size + (key === grow ? KEY_STEP : -KEY_STEP));
    }
  };

  return (
    <hr
      aria-orientation={side === 'bottom' ? 'horizontal' : 'vertical'}
      aria-label={props.label}
      aria-valuenow={size}
      aria-valuemin={smallest}
      aria-valuemax={largest}
      tabIndex={0}
      onPointerDown={startDragging}
      onKeyDown={moveWithKeys}
      data-side={side}
      className="panel-handle"
    />
  );
}

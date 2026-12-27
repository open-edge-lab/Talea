import type { KeyboardEvent, PointerEvent } from 'react';

/** Per ogni lato, quali tasti cambiano la misura e in che verso il pannello si allarga. */
const SIDES = {
  left: { grow: 'ArrowRight', shrink: 'ArrowLeft', sign: 1 },
  right: { grow: 'ArrowLeft', shrink: 'ArrowRight', sign: -1 },
  bottom: { grow: 'ArrowUp', shrink: 'ArrowDown', sign: -1 },
} as const;
const KEY_STEP = 16;

/** Fra quali misure si può scegliere. */
export interface PanelLimits {
  readonly smallest: number;
  readonly largest: number;
}

/** Bordo di un pannello, da trascinare o spostare con le frecce. */
export function PanelHandle(props: {
  readonly label: string;
  /** Larghezza del pannello o, se sta in basso, altezza. */
  readonly size: number;
  readonly limits: PanelLimits;
  /** Lato su cui sta il pannello da allargare. */
  readonly side: keyof typeof SIDES;
  readonly onResize: (size: number) => void;
  /** Per un pannello che si può ridurre: succede stringendolo ben oltre la misura più piccola. */
  readonly onCollapse?: () => void;
}) {
  const { size, side, onResize, onCollapse } = props;
  const { smallest, largest } = props.limits;
  const { grow, shrink, sign } = SIDES[side];
  const resize = (wanted: number) =>
    onResize(Math.round(Math.min(largest, Math.max(smallest, wanted))));
  const position = (event: { readonly clientX: number; readonly clientY: number }) =>
    side === 'bottom' ? event.clientY : event.clientX;

  const startDragging = (event: PointerEvent<HTMLHRElement>) => {
    const { currentTarget: handle, pointerId } = event;
    const start = position(event);
    const follow = (moved: globalThis.PointerEvent) => {
      const wanted = size + (position(moved) - start) * sign;
      if (onCollapse !== undefined && wanted < smallest / 2) {
        onCollapse();
      } else {
        resize(wanted);
      }
    };
    handle.setPointerCapture(pointerId);
    handle.addEventListener('pointermove', follow);
    handle.addEventListener(
      'lostpointercapture',
      () => handle.removeEventListener('pointermove', follow),
      { once: true },
    );
  };

  const moveWithKeys = ({ key }: KeyboardEvent) => {
    if (key === grow) {
      resize(size + KEY_STEP);
    } else if (key === shrink && size <= smallest) {
      onCollapse?.();
    } else if (key === shrink) {
      resize(size - KEY_STEP);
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

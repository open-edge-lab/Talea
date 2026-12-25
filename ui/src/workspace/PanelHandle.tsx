import type { KeyboardEvent, PointerEvent } from 'react';

const NARROWEST = 180;
const WIDEST = 560;
const KEY_STEP = 16;

/** Bordo fra due pannelli, da trascinare o spostare con le frecce. */
export function PanelHandle(props: {
  readonly label: string;
  readonly width: number;
  /** Lato su cui sta il pannello da allargare. */
  readonly side: 'left' | 'right';
  readonly onResize: (width: number) => void;
}) {
  const { width, side, onResize } = props;
  const sign = side === 'left' ? 1 : -1;
  const resize = (next: number) => onResize(Math.min(WIDEST, Math.max(NARROWEST, next)));

  const startDragging = (event: PointerEvent<HTMLHRElement>) => {
    const { currentTarget: handle, pointerId, clientX: start } = event;
    const follow = (moved: globalThis.PointerEvent) =>
      resize(width + (moved.clientX - start) * sign);
    handle.setPointerCapture(pointerId);
    handle.addEventListener('pointermove', follow);
    handle.addEventListener(
      'lostpointercapture',
      () => handle.removeEventListener('pointermove', follow),
      { once: true },
    );
  };

  const moveWithKeys = ({ key }: KeyboardEvent) => {
    if (key === 'ArrowLeft' || key === 'ArrowRight') {
      resize(width + (key === 'ArrowRight' ? KEY_STEP : -KEY_STEP) * sign);
    }
  };

  return (
    <hr
      aria-orientation="vertical"
      aria-label={props.label}
      aria-valuenow={width}
      aria-valuemin={NARROWEST}
      aria-valuemax={WIDEST}
      tabIndex={0}
      onPointerDown={startDragging}
      onKeyDown={moveWithKeys}
      data-side={side}
      className="panel-handle"
    />
  );
}

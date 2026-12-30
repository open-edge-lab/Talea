import type { ReactNode } from 'react';

/** Disegni su una griglia di 16 punti, a tratto. */
const SHAPES = {
  branch: (
    <>
      <path d="M5 4.8v6.4M5 10.2c0-3.4 5.8-1.9 5.8-5.2" />
      <circle cx="5" cy="3.2" r="1.6" />
      <circle cx="5" cy="12.8" r="1.6" />
      <circle cx="10.8" cy="3.4" r="1.6" />
    </>
  ),
  remote: <path d="M4.6 12.6h6.9a2.7 2.7 0 0 0 .4-5.4 4 4 0 0 0-7.7-.7 3.1 3.1 0 0 0 .4 6.1z" />,
  local: (
    <>
      <rect x="3.4" y="3.4" width="9.2" height="6.6" rx="1" />
      <path d="M1.8 12.6h12.4" />
    </>
  ),
  tag: (
    <>
      <path d="M2.6 7.3V3.1a.5.5 0 0 1 .5-.5h4.2l5.9 5.9a.8.8 0 0 1 0 1.1l-3.6 3.6a.8.8 0 0 1-1.1 0z" />
      <circle cx="5.4" cy="5.4" r=".6" />
    </>
  ),
  receive: <path d="M8 2.5v7.3M4.8 7 8 10.2 11.2 7M3 13.5h10" />,
  send: <path d="M8 10.8V3.5M4.8 6.3 8 3.1l3.2 3.2M3 13.5h10" />,
  stash: <path d="M2.5 9.3 4.4 3.5h7.2l1.9 5.8v3.2h-11zM2.5 9.3h3.2l1 1.6h2.6l1-1.6h3.2" />,
  folder: <path d="M2.2 12.6V3.4h4l1.5 1.9h6.1v7.3z" />,
  search: (
    <>
      <circle cx="7" cy="7" r="4.2" />
      <path d="m10.2 10.2 3.4 3.4" />
    </>
  ),
  filter: <path d="M2.5 4.2h11M4.6 8h6.8M6.7 11.8h2.6" />,
  hide: (
    <>
      <path d="M1.8 8S4.2 3.9 8 3.9 14.2 8 14.2 8 11.8 12.1 8 12.1 1.8 8 1.8 8z" />
      <circle cx="8" cy="8" r="1.8" />
    </>
  ),
  isolate: (
    <>
      <circle cx="8" cy="8" r="2" />
      <path d="M2.5 5.5v-3h3M10.5 2.5h3v3M13.5 10.5v3h-3M5.5 13.5h-3v-3" />
    </>
  ),
  right: <path d="m6 4 4 4-4 4" />,
  up: <path d="m4 10 4-4 4 4" />,
  down: <path d="m4 6 4 4 4-4" />,
  close: <path d="m4 4 8 8M12 4l-8 8" />,
  unfold: <path d="m5 5.5 3-3 3 3M5 10.5l3 3 3-3" />,
  settings: (
    <>
      <circle cx="8" cy="8" r="4.3" />
      <circle cx="8" cy="8" r="1.5" />
      <path d="M8 1.7v2M8 12.3v2M1.7 8h2M12.3 8h2M3.55 3.55l1.4 1.4M11.05 11.05l1.4 1.4M3.55 12.45l1.4-1.4M11.05 4.95l1.4-1.4" />
    </>
  ),
  panel: (
    <>
      <rect x="2.4" y="3.2" width="11.2" height="9.6" rx="1.2" />
      <path d="M6.2 3.2v9.6" />
    </>
  ),
  history: (
    <>
      <circle cx="8" cy="8" r="5.6" />
      <path d="M8 4.8V8l2.2 1.4" />
    </>
  ),
  undo: <path d="M5.8 3 2.8 6l3 3M3 6h6.4a3.6 3.6 0 0 1 0 7.2H6" />,
  plus: <path d="M8 3.4v9.2M3.4 8h9.2" />,
  minus: <path d="M3.4 8h9.2" />,
  discard: <path d="M3 4.6h10M6.2 4.6V3h3.6v1.6M4.4 4.6l.6 8.4h6l.6-8.4" />,
  warning: <path d="M8 2.8 14 13H2zM8 6.6v3.2M8 11.4v.2" />,
  check: <path d="m3.4 8.4 3 3 6.2-6.6" />,
  terminal: (
    <>
      <rect x="2" y="3" width="12" height="10" rx="1.2" />
      <path d="m4.6 6 2.2 2-2.2 2M8.4 10.4h3" />
    </>
  ),
  person: (
    <>
      <circle cx="8" cy="5.4" r="2.6" />
      <path d="M2.9 13.4a5.2 5.2 0 0 1 10.2 0" />
    </>
  ),
  comment: <path d="M3 3.4h10v7.2H7.4L4.6 13v-2.4H3z" />,
  external: <path d="M9.2 2.8h4v4M13 3 7.6 8.4M11.4 9.6v3.6H2.8V4.6h3.6" />,
  refresh: <path d="M13 8a5 5 0 1 1-1.5-3.6M13 2.6v2.8h-2.8" />,
} satisfies Readonly<Record<string, ReactNode>>;

export type IconName = keyof typeof SHAPES;

/** Icona decorativa: il significato sta sempre nel testo o nell'etichetta di chi la contiene. */
export function Icon(props: { readonly name: IconName; readonly isSmall?: boolean }) {
  return (
    <svg
      viewBox="0 0 16 16"
      aria-hidden="true"
      className={props.isSmall === true ? 'icon size-3' : 'icon'}
    >
      {SHAPES[props.name]}
    </svg>
  );
}

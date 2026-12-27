import { usePreference } from '../state/use-preference';

const VIEWS = ['closed', 'collapsed', 'open'] as const;

/** Com'è il log dei comandi: chiuso, ridotto alla sua barra o aperto. */
export type LogView = (typeof VIEWS)[number];

export function useLogView(): readonly [LogView, (view: LogView) => void] {
  return usePreference('log.panel', VIEWS, 'closed');
}

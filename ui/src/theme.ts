import { useSyncExternalStore } from 'react';
import { followPreferences, readPreference, usePreference } from './state/use-preference';

type Theme = 'light' | 'dark';

/** Ciò che l'utente può scegliere: un tema, o quello del sistema. */
export const APPEARANCES = ['system', 'light', 'dark'] as const;
export type Appearance = (typeof APPEARANCES)[number];

const NAME = 'theme';
const systemTheme = window.matchMedia('(prefers-color-scheme: dark)');

function chosenAppearance(): Appearance {
  return readPreference(NAME, APPEARANCES, 'system');
}

export function useAppearance(): readonly [Appearance, (appearance: Appearance) => void] {
  return usePreference<Appearance>(NAME, APPEARANCES, 'system');
}

/** Da chiamare all'avvio, prima di disegnare la pagina. Poi segue da solo ciò che sceglie l'utente. */
export function startTheme(): void {
  applyTheme();
  followPreferences(applyTheme);
}

function applyTheme(): void {
  const chosen = chosenAppearance();
  document.documentElement.style.colorScheme = chosen === 'system' ? '' : chosen;
}

function currentTheme(): Theme {
  const chosen = chosenAppearance();
  if (chosen !== 'system') {
    return chosen;
  }
  return systemTheme.matches === true ? 'dark' : 'light';
}

function followTheme(follower: () => void): () => void {
  const stop = followPreferences(follower);
  systemTheme.addEventListener('change', follower);
  return () => {
    stop();
    systemTheme.removeEventListener('change', follower);
  };
}

/** Tema in uso: quello scelto dall'utente o, senza una scelta, quello del sistema. */
export function useTheme(): Theme {
  return useSyncExternalStore(followTheme, currentTheme);
}

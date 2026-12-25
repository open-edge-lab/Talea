import { useSyncExternalStore } from 'react';

type Theme = 'light' | 'dark';

const STORAGE_KEY = 'talea.theme';
const systemTheme = window.matchMedia('(prefers-color-scheme: dark)');
const listeners = new Set<() => void>();

systemTheme.addEventListener('change', notify);

function notify(): void {
  for (const listener of listeners) {
    listener();
  }
}

function chosenTheme(): Theme | null {
  const saved = localStorage.getItem(STORAGE_KEY);
  return saved === 'light' || saved === 'dark' ? saved : null;
}

/** Tema in uso: quello scelto dall'utente o, senza una scelta, quello del sistema. */
function currentTheme(): Theme {
  return chosenTheme() ?? (systemTheme.matches === true ? 'dark' : 'light');
}

/** Da chiamare all'avvio, prima di disegnare la pagina. */
export function applyTheme(): void {
  document.documentElement.style.colorScheme = chosenTheme() ?? '';
}

export function toggleTheme(): void {
  localStorage.setItem(STORAGE_KEY, currentTheme() === 'dark' ? 'light' : 'dark');
  applyTheme();
  notify();
}

export function useTheme(): Theme {
  return useSyncExternalStore((listener) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  }, currentTheme);
}

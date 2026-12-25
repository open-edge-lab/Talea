import { isTauri } from '@tauri-apps/api/core';
import { exchangeLoginCode, httpTransport } from './http';
import { tauriTransport } from './tauri';
import type { Failure, Transport } from './transport';

const TOKEN_KEY = 'talea.sessionToken';

export type Session =
  | { readonly kind: 'connecting' }
  | { readonly kind: 'connected'; readonly transport: Transport; readonly shell: Shell }
  /** Il browser non ha un accesso valido: serve un nuovo link. */
  | { readonly kind: 'signed_out'; readonly failure: Failure | null };

/** Dove gira l'interfaccia. */
export type Shell = 'desktop' | 'browser';

/**
 * Stabilisce come parlare con il motore.
 *
 * Il token sta in `sessionStorage`: vale solo per questa scheda e questa porta, mentre un cookie
 * verrebbe inviato a ogni altra app in ascolto su `localhost`.
 */
export async function connect(onSessionLost: () => void): Promise<Session> {
  if (isTauri() === true) {
    return { kind: 'connected', transport: tauriTransport, shell: 'desktop' };
  }
  const code = takeLoginCode();
  if (code !== null) {
    const exchange = await exchangeLoginCode(code);
    if (exchange.ok === false) {
      return { kind: 'signed_out', failure: exchange.failure };
    }
    sessionStorage.setItem(TOKEN_KEY, exchange.value.sessionToken);
  }
  const token = sessionStorage.getItem(TOKEN_KEY);
  if (token === null) {
    return { kind: 'signed_out', failure: null };
  }
  const transport = httpTransport(token, () => {
    sessionStorage.removeItem(TOKEN_KEY);
    onSessionLost();
  });
  return { kind: 'connected', transport, shell: 'browser' };
}

/** Legge il codice dal link di accesso e lo toglie subito da indirizzo e cronologia. */
function takeLoginCode(): string | null {
  const code = new URLSearchParams(window.location.hash.slice(1)).get('code');
  if (code !== null) {
    window.history.replaceState(null, '', window.location.pathname);
  }
  return code;
}

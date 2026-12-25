import { invoke } from '@tauri-apps/api/core';
import { transportOver } from './transport';

/** Collegamento usato dalla finestra desktop: chiama il motore nello stesso processo. */
export const tauriTransport = transportOver((name, input) =>
  invoke<unknown>('call_operation', { name, input }).then(
    (content) => ({ succeeded: true, content }),
    // Tauri consegna come rifiuto l'errore restituito dal comando Rust.
    (error: unknown) => ({ succeeded: false, content: error }),
  ),
);

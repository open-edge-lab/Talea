import type { ErrorCode } from '../../generated/api';

/** Che cosa dire all'utente per ogni errore del motore. */
export type ErrorMessages = Readonly<Record<ErrorCode, string>>;

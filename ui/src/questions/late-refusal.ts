import { createContext } from 'react';
import type { Failure } from '../transport/transport';

/** Chi mostra il fallimento di una domanda che non c'è più, perché un'altra ne ha preso il posto. */
export const LateRefusal = createContext<(failure: Failure) => void>(() => {});

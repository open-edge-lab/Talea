import { useEffect, useState } from 'react';

const MINUTE_MS = 60_000;

/** Ora corrente, aggiornata ogni minuto: basta per le date scritte come "oggi" e "5 minuti fa". */
export function useNow(): Date {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    const timer = setInterval(() => setNow(new Date()), MINUTE_MS);
    return () => clearInterval(timer);
  }, []);
  return now;
}

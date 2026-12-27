import { useState } from 'react';
import { useWindowHeight } from '../components/use-window-height';
import type { PanelLimits } from '../workspace/PanelHandle';

const STORAGE_KEY = 'talea.log.height';
const INITIAL = 240;
/** Sotto questa altezza, oltre al titolo non si leggerebbe più nulla. */
const SMALLEST = 100;
/** Spazio che il log lascia sempre alla barra in alto, a un po' di grafo e alla riga in basso. */
const SPARED = 200;

interface LogHeight {
  readonly height: number;
  readonly limits: PanelLimits;
  readonly choose: (height: number) => void;
}

/** Altezza del log aperto, ricordata fra un avvio e l'altro. In una finestra bassa vale quella che ci sta. */
export function useLogHeight(): LogHeight {
  const largest = Math.max(SMALLEST, useWindowHeight() - SPARED);
  // Ciò che manca, o non è un numero, vale l'altezza iniziale.
  const [chosen, setChosen] = useState(() => Number(localStorage.getItem(STORAGE_KEY)) || INITIAL);
  return {
    height: Math.min(largest, chosen),
    limits: { smallest: SMALLEST, largest },
    choose: (height) => {
      localStorage.setItem(STORAGE_KEY, String(height));
      setChosen(height);
    },
  };
}

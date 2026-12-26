import { useState } from 'react';

const STORAGE_KEY = 'talea.panels';

/** Larghezza dei pannelli laterali, altezza di quello in basso. */
export interface PanelSizes {
  readonly references: number;
  readonly details: number;
  readonly log: number;
}

const INITIAL: PanelSizes = { references: 244, details: 364, log: 240 };

/** Misure dei pannelli, ricordate fra un avvio e l'altro. */
export function usePanelSizes(): readonly [PanelSizes, (change: Partial<PanelSizes>) => void] {
  const [sizes, setSizes] = useState<PanelSizes>(readSaved);
  const change = (changed: Partial<PanelSizes>) => {
    const next = { ...sizes, ...changed };
    localStorage.setItem(STORAGE_KEY, `${next.references},${next.details},${next.log}`);
    setSizes(next);
  };
  return [sizes, change];
}

function readSaved(): PanelSizes {
  const saved = (localStorage.getItem(STORAGE_KEY) ?? '').split(',').map(Number);
  // Quelle che mancano, o non sono numeri, restano quelle iniziali.
  const size = (index: number, initial: number) => {
    const value = saved[index];
    return value !== undefined && value > 0 ? value : initial;
  };
  return {
    references: size(0, INITIAL.references),
    details: size(1, INITIAL.details),
    log: size(2, INITIAL.log),
  };
}

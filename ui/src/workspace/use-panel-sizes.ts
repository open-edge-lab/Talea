import { useState } from 'react';
import type { PanelLimits } from './PanelHandle';

const STORAGE_KEY = 'talea.panels';

/** Larghezza dei pannelli laterali. */
export interface PanelSizes {
  readonly references: number;
  readonly details: number;
}

const INITIAL: PanelSizes = { references: 244, details: 364 };
export const PANEL_LIMITS: PanelLimits = { smallest: 180, largest: 560 };

/** Misure dei pannelli laterali, ricordate fra un avvio e l'altro. */
export function usePanelSizes(): readonly [PanelSizes, (change: Partial<PanelSizes>) => void] {
  const [sizes, setSizes] = useState<PanelSizes>(readSaved);
  const change = (changed: Partial<PanelSizes>) => {
    const next = { ...sizes, ...changed };
    localStorage.setItem(STORAGE_KEY, `${next.references},${next.details}`);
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
  };
}

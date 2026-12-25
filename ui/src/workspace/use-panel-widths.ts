import { useState } from 'react';

const STORAGE_KEY = 'talea.panels';

export interface PanelWidths {
  readonly references: number;
  readonly details: number;
}

const INITIAL: PanelWidths = { references: 244, details: 364 };

/** Larghezze dei pannelli laterali, ricordate fra un avvio e l'altro. */
export function usePanelWidths(): readonly [PanelWidths, (change: Partial<PanelWidths>) => void] {
  const [widths, setWidths] = useState<PanelWidths>(readSaved);
  const change = (changed: Partial<PanelWidths>) => {
    const next = { ...widths, ...changed };
    localStorage.setItem(STORAGE_KEY, `${next.references},${next.details}`);
    setWidths(next);
  };
  return [widths, change];
}

function readSaved(): PanelWidths {
  const [references, details] = (localStorage.getItem(STORAGE_KEY) ?? '').split(',').map(Number);
  return references !== undefined && details !== undefined && references > 0 && details > 0
    ? { references, details }
    : INITIAL;
}

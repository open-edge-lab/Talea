/** Colori del tema in uso, nella forma che serve a un canvas. */
export interface GraphColors {
  readonly surface: string;
  /** Indice 0 per la storia del branch corrente, poi le altre linee. */
  readonly lanes: readonly string[];
}

const LANES = ['--trunk', '--lane-1', '--lane-2', '--lane-3', '--lane-4', '--lane-5'];

/** Un canvas non conosce le variabili CSS: si leggono dal valore calcolato su un elemento. */
export function readColors(container: HTMLElement): GraphColors {
  const probe = document.createElement('i');
  probe.hidden = true;
  container.append(probe);
  const resolve = (variable: string) => {
    probe.style.color = `var(${variable})`;
    return getComputedStyle(probe).color;
  };
  const colors = { surface: resolve('--surface'), lanes: LANES.map(resolve) };
  probe.remove();
  return colors;
}

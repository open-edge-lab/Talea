/** Percorsi di cartelle del PC su cui gira il motore: può non essere quello del browser. */

const SEPARATORS = /[\\/]/;

/** Una cartella dentro un'altra, scritta come l'altra. */
export function insideFolder(parent: string, name: string): string {
  const separator = parent.includes('\\') === true ? '\\' : '/';
  const start = parent.replace(/[\\/]+$/, '');
  return `${start}${separator}${name}`;
}

/** La cartella che ne contiene un'altra. Vuota se non ce n'è una sopra. */
export function folderAround(folder: string): string {
  const end = folder.replace(/[\\/]+$/, '').search(/[\\/][^\\/]*$/);
  if (end === -1) {
    return '';
  }
  const parent = folder.slice(0, end);
  // `D:` da solo è un'altra cosa: la cartella in cui si trova quell'unità.
  return parent === '' || parent.endsWith(':') === true ? folder.slice(0, end + 1) : parent;
}

/** L'ultima parte di un percorso. */
export function nameOfFolder(folder: string): string {
  return folder.split(SEPARATORS).at(-1) ?? '';
}

/** Nome che git darebbe alla cartella, clonando da questo indirizzo. */
export function nameFromAddress(address: string): string {
  const place = address
    .trim()
    .replace(/[\\/]+$/, '')
    .replace(/[\\/]\.git$/, '')
    .replace(/\.git$/, '');
  return place.split(/[\\/:]/).at(-1) ?? '';
}

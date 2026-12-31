/** Posizione del cursore in un testo, contando da zero. */
export interface Caret {
  readonly line: number;
  readonly column: number;
}

export function caretIn({ value, selectionStart }: HTMLTextAreaElement): Caret {
  const before = value.slice(0, selectionStart).split('\n');
  return { line: before.length - 1, column: before.at(-1)?.length ?? 0 };
}

/** Oltre la fine del testo, o di una riga, si ferma lì. */
export function placeCaret(field: HTMLTextAreaElement, { line, column }: Caret): void {
  const lines = field.value.split('\n');
  const row = Math.min(line, lines.length - 1);
  const before = lines.slice(0, row).reduce((sum, text) => sum + text.length + 1, 0);
  const position = before + columnIn(lines[row] ?? '', column);
  field.focus({ preventScroll: true });
  field.setSelectionRange(position, position);
  revealCaret(field);
}

/** Un'emoji occupa due posti, e in mezzo il cursore la romperebbe. */
function columnIn(text: string, column: number): number {
  const isInside = /^[\ud800-\udbff][\udc00-\udfff]/.test(text.slice(Math.max(column - 1, 0)));
  return Math.min(isInside === true && column > 0 ? column - 1 : column, text.length);
}

/** Il campo è alto quanto il suo testo, e a scorrere è ciò che lo contiene: il browser non ci pensa sempre da solo. */
export function revealCaret(field: HTMLTextAreaElement): void {
  const pane = field.closest('[data-pane]');
  if (pane === null) {
    return;
  }
  const height = Number.parseFloat(getComputedStyle(field).lineHeight);
  const start = field.getBoundingClientRect().top - pane.getBoundingClientRect().top;
  const top = start + caretIn(field).line * height;
  if (top < 0) {
    pane.scrollTop += top;
  } else if (top + height > pane.clientHeight) {
    pane.scrollTop += top + height - pane.clientHeight;
  }
}

/** Dove finisce ciò che è cambiato fra due testi: lì va il cursore, tornando indietro. */
export function changeEnd(before: string, after: string): Caret {
  const longest = Math.min(before.length, after.length);
  // Prima l'inizio: di due lettere uguali di seguito, quella che cambia è la seconda.
  let same = 0;
  while (same < longest && before[same] === after[same]) {
    same += 1;
  }
  let kept = 0;
  while (kept < longest - same && before.at(-1 - kept) === after.at(-1 - kept)) {
    kept += 1;
  }
  const start = after.slice(0, after.length - kept).split('\n');
  return { line: start.length - 1, column: start.at(-1)?.length ?? 0 };
}

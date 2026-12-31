/**
 * Vero se il tasto serve a comporre un carattere, per esempio in giapponese: Invio, Esc e le frecce sono per l'elenco
 * delle proposte. Safari manda quello che lo chiude a composizione finita, e lo si riconosce solo dal codice.
 */
export function isForInputMethod(event: KeyboardEvent): boolean {
  return event.isComposing === true || event.keyCode === 229;
}

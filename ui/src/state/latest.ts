/**
 * Riconosce le risposte superate: di più richieste dello stesso tipo conta solo l'ultima partita.
 *
 * `start` va chiamata prima di inviare; ciò che restituisce dice, all'arrivo, se la risposta serve
 * ancora.
 */
export interface Latest {
  readonly start: () => () => boolean;
}

export function createLatest(): Latest {
  let latest = 0;
  return {
    start: () => {
      latest += 1;
      const mine = latest;
      return () => mine === latest;
    },
  };
}

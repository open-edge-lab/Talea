// Che cosa ha scelto l'utente, parte per parte, e il risultato che ne viene.
'use strict';

(() => {
  /**
   * Scelte su un file. Di ogni scontro si ricordano le righe prese, nell'ordine in cui le parti sono state scelte, oppure
   * il testo scritto a mano, che vince su tutto.
   */
  Prototype.startChoices = ({ parts }) => {
    const taken = parts.map(() => []);
    const written = parts.map(() => null);
    const clashes = parts.flatMap(({ kind }, index) => (kind === 'clash' ? [index] : []));

    const linesOf = (index) => {
      const part = parts[index];
      if (written[index] !== null) {
        return written[index].split('\n').map((text) => ({ text, from: 'you' }));
      }
      if (part.kind === 'same') {
        return part.ours.map((text) => ({ text, from: null }));
      }
      if (part.kind === 'joined') {
        return part[part.from].map((text) => ({ text, from: part.from }));
      }
      const sides = [...new Set(taken[index].map(({ side }) => side))];
      return sides.flatMap((side) => part[side].flatMap((text, line) => (taken[index].some((it) => it.side === side && it.line === line) ? [{ text, from: side }] : [])));
    };
    const isTaken = (index, side, line) => taken[index].some((it) => it.side === side && it.line === line);
    const all = (index, side) => parts[index][side].map((_, line) => ({ side, line }));
    const isWhole = (index, side) => parts[index][side].length > 0 && parts[index][side].every((_, line) => isTaken(index, side, line));
    const isDecided = (index) => written[index] !== null || taken[index].length > 0;

    return {
      clashes,
      linesOf,
      isTaken,
      isWhole,
      isDecided,
      isWritten: (index) => written[index] !== null,
      left: () => clashes.filter((index) => isDecided(index) === false).length,
      /** Prende o lascia un'intera parte. Prendendole entrambe conta l'ordine. */
      toggle: (index, side) => {
        const others = taken[index].filter((it) => it.side !== side);
        taken[index] = isWhole(index, side) ? others : [...others, ...all(index, side)];
        written[index] = null;
      },
      toggleLine: (index, side, line) => {
        taken[index] = isTaken(index, side, line) ? taken[index].filter((it) => it.side !== side || it.line !== line) : [...taken[index], { side, line }];
        written[index] = null;
      },
      takeEverywhere: (side) => {
        for (const index of clashes) {
          taken[index] = all(index, side);
          written[index] = null;
        }
      },
      write: (index, text) => (written[index] = text),
      restart: () => {
        for (const index of parts.keys()) {
          taken[index] = [];
          written[index] = null;
        }
      },
    };
  };
})();

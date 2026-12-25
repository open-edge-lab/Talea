const DAY_MS = 24 * 60 * 60 * 1000;
const UNITS = [
  { unit: 'year', seconds: 365 * 24 * 3600 },
  { unit: 'month', seconds: 30 * 24 * 3600 },
  { unit: 'day', seconds: 24 * 3600 },
  { unit: 'hour', seconds: 3600 },
  { unit: 'minute', seconds: 60 },
] as const;

/** Date scritte come si usa in una lingua. Gli istanti sono in secondi dal 1970, come in git. */
export interface Dates {
  /** Per gli elenchi: l'ora compare solo per i giorni vicini. */
  readonly short: (seconds: number, now: Date) => string;
  readonly full: (seconds: number) => string;
  /** Per esempio "12 minuti fa". */
  readonly elapsed: (seconds: number, now: Date) => string;
}

export function createDates(
  locale: string,
  words: { readonly today: string; readonly yesterday: string },
): Dates {
  const time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' });
  const day = new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'short' });
  const dayAndYear = new Intl.DateTimeFormat(locale, { dateStyle: 'medium' });
  const full = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' });
  const relative = new Intl.RelativeTimeFormat(locale);
  return {
    short: (seconds, now) => {
      const date = new Date(seconds * 1000);
      const midnight = new Date(now).setHours(0, 0, 0, 0);
      if (date.getTime() >= midnight && date <= now) {
        return `${words.today} ${time.format(date)}`;
      }
      if (date.getTime() >= midnight - DAY_MS && date <= now) {
        return `${words.yesterday} ${time.format(date)}`;
      }
      const isThisYear = date.getFullYear() === now.getFullYear();
      return (isThisYear === true ? day : dayAndYear).format(date);
    },
    full: (seconds) => full.format(new Date(seconds * 1000)),
    elapsed: (seconds, now) => {
      const passed = Math.max(0, now.getTime() / 1000 - seconds);
      const fitting = UNITS.find((unit) => passed >= unit.seconds) ?? {
        unit: 'minute',
        seconds: 60,
      };
      return relative.format(-Math.round(passed / fitting.seconds), fitting.unit);
    },
  };
}

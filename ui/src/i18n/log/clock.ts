/** Ore e durate scritte come si usa in una lingua. */
export interface Clock {
  /** Millisecondi dal 1970. */
  readonly time: (milliseconds: number) => string;
  readonly duration: (milliseconds: number) => string;
}

const SECOND_MS = 1000;
const MINUTE_MS = 60 * SECOND_MS;

export function createClock(locale: string): Clock {
  const time = new Intl.DateTimeFormat(locale, { timeStyle: 'medium' });
  const units = {
    millisecond: createUnit(locale, 'millisecond', 0),
    second: createUnit(locale, 'second', 1),
    minute: createUnit(locale, 'minute', 1),
  };
  return {
    time: (milliseconds) => time.format(new Date(milliseconds)),
    duration: (milliseconds) => {
      if (milliseconds < SECOND_MS) {
        return units.millisecond.format(milliseconds);
      }
      return milliseconds < MINUTE_MS
        ? units.second.format(milliseconds / SECOND_MS)
        : units.minute.format(milliseconds / MINUTE_MS);
    },
  };
}

function createUnit(locale: string, unit: string, decimals: number): Intl.NumberFormat {
  return new Intl.NumberFormat(locale, { style: 'unit', unit, maximumFractionDigits: decimals });
}

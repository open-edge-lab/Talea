const UNITS = [
  { unit: 'hour', seconds: 3600 },
  { unit: 'minute', seconds: 60 },
] as const;

/** Quanto è durato qualcosa, in breve: "40 s", "6 min", "1,5 h". */
export function createDuration(locale: string): (seconds: number) => string {
  return (seconds) => {
    const { unit, seconds: size } = UNITS.find((it) => seconds >= it.seconds) ?? {
      unit: 'second',
      seconds: 1,
    };
    const format = new Intl.NumberFormat(locale, {
      style: 'unit',
      unit,
      unitDisplay: 'short',
      maximumFractionDigits: unit === 'hour' ? 1 : 0,
    });
    return format.format(seconds / size);
  };
}

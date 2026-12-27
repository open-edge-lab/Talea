const UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte'] as const;
const STEP = 1000;

/** Scrive una quantità di dati con l'unità più comoda, come "1,2 MB". */
export function createBytes(locale: string): (bytes: number) => string {
  return (bytes) => {
    const exponent = bytes < 1 ? 0 : Math.floor(Math.log10(bytes) / Math.log10(STEP));
    const unit = UNITS[Math.min(exponent, UNITS.length - 1)] ?? 'byte';
    const amount = bytes / STEP ** UNITS.indexOf(unit);
    const maximumFractionDigits = amount < 10 && unit !== 'byte' ? 1 : 0;
    return new Intl.NumberFormat(locale, { style: 'unit', unit, maximumFractionDigits }).format(
      amount,
    );
  };
}

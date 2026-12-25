/** Scrittura dei risultati, uno per riga. */
const REPETITIONS = 15;

export function report(name: string, value: string): void {
  process.stdout.write(`${name.padEnd(36)} ${value.padStart(10)}\n`);
}

export function megabytes(bytes: number): string {
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export function milliseconds(duration: number): string {
  return `${duration.toFixed(0)} ms`;
}

/** Durata tipica di un'azione, ripetuta abbastanza da ignorare i casi fortunati e sfortunati. */
export async function median(
  action: () => Promise<unknown>,
  repetitions = REPETITIONS,
): Promise<string> {
  const times: number[] = [];
  for (let repetition = 0; repetition < repetitions; repetition += 1) {
    const started = performance.now();
    await action();
    times.push(performance.now() - started);
  }
  return milliseconds(middle(times));
}

export function middle(values: readonly number[]): number {
  const sorted = [...values].sort((first, second) => first - second);
  return sorted[Math.floor(sorted.length / 2)] ?? Number.NaN;
}

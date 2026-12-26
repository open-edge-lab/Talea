import type { ColoringRequest } from './coloring';
import { NO_COLORS, type SideColors } from './colors';
import { languageOf } from './languages';
import { tokenize } from './tokens';

/** Programma del thread che colora il codice. */
self.addEventListener('message', (event: MessageEvent<ColoringRequest>) => {
  void answer(event.data);
});

async function answer({ path, before, after }: ColoringRequest): Promise<void> {
  const parser = await languageOf(path)?.();
  const color = (lines: readonly string[]) =>
    parser === undefined ? NO_COLORS : tokenize(lines, parser);
  const colors: SideColors = { before: color(before), after: color(after) };
  self.postMessage(colors);
}

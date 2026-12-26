import type { Parser } from '@lezer/common';
import { highlightTree, tagHighlighter, tags } from '@lezer/highlight';
import type { LineColors } from './colors';

/** Pochi colori: devono aiutare a leggere, non competere con ciò che è cambiato. */
const HIGHLIGHTER = tagHighlighter([
  { tag: [tags.keyword, tags.modifier, tags.operatorKeyword, tags.tagName], class: 'code-keyword' },
  {
    tag: [tags.string, tags.special(tags.string), tags.regexp, tags.attributeValue],
    class: 'code-text',
  },
  { tag: [tags.comment, tags.meta], class: 'code-comment' },
  {
    tag: [tags.number, tags.bool, tags.null, tags.atom, tags.typeName, tags.className],
    class: 'code-value',
  },
  { tag: tags.heading, class: 'code-heading' },
]);

/** Tratti da colorare in ogni riga di un testo. */
export function tokenize(lines: readonly string[], parser: Parser): LineColors {
  const names: string[] = [];
  const starts: number[] = [0];
  const spans: number[] = [];
  let start = 0;
  const line = () => starts.length - 1;
  const nextLine = () => {
    start += (lines[line()]?.length ?? 0) + 1;
    starts.push(spans.length / 3);
  };
  // I tratti arrivano in ordine, ma uno può coprire più righe: un commento lungo, per esempio.
  const put = (from: number, to: number, name: string) => {
    const known = names.indexOf(name);
    const color = known === -1 ? names.push(name) - 1 : known;
    while (line() < lines.length) {
      const end = start + (lines[line()]?.length ?? 0);
      const [first, last] = [Math.max(from, start) - start, Math.min(to, end) - start];
      if (first < last) {
        spans.push(first, last, color);
      }
      if (to <= end) {
        return;
      }
      nextLine();
    }
  };
  highlightTree(parser.parse(lines.join('\n')), HIGHLIGHTER, put);
  while (line() < lines.length) {
    nextLine();
  }
  return { names, starts: Uint32Array.from(starts), spans: Uint32Array.from(spans) };
}

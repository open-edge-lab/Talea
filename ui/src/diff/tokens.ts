import type { Parser } from '@lezer/common';
import { highlightTree, tagHighlighter, tags } from '@lezer/highlight';
import type { Token } from './pieces';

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
export function tokenize(lines: readonly string[], parser: Parser): readonly (readonly Token[])[] {
  const tokens: Token[][] = lines.map(() => []);
  let line = 0;
  let start = 0;
  // I tratti arrivano in ordine, ma uno può coprire più righe: un commento lungo, per esempio.
  const put = (from: number, to: number, name: string) => {
    while (line < lines.length && start < to) {
      const end = start + (lines[line]?.length ?? 0);
      if (from < end) {
        const piece = { from: Math.max(from, start) - start, to: Math.min(to, end) - start, name };
        if (piece.from < piece.to) {
          tokens[line]?.push(piece);
        }
      }
      if (to <= end) {
        return;
      }
      line += 1;
      start = end + 1;
    }
  };
  highlightTree(parser.parse(lines.join('\n')), HIGHLIGHTER, put);
  return tokens;
}

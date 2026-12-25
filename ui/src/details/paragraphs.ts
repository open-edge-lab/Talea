/**
 * Divide in paragrafi il testo di un commit.
 *
 * Di solito va a capo ogni 72 caratteri: in un pannello stretto le righe si spezzerebbero due volte.
 * I paragrafi tornano interi; elenchi, righe rientrate e firme finali restano come sono scritti.
 */
export function paragraphs(body: string): readonly string[] {
  return body
    .split(/\n{2,}/)
    .filter((block) => block.trim() !== '')
    .map((block) => block.trimEnd().replace(/\n(?![-*\s]|\d+[.)]|[A-Za-z][\w-]*: )/g, ' '));
}

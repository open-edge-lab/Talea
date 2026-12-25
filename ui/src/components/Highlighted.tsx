/** Testo con le parole cercate evidenziate. */
export function Highlighted(props: { readonly text: string; readonly words: readonly string[] }) {
  const { text, words } = props;
  if (words.length === 0) {
    return text;
  }
  const escaped = words.map((word) => word.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
  // Con un gruppo nella divisione, le parti dispari sono quelle trovate.
  const parts = text.split(new RegExp(`(${escaped.join('|')})`, 'gi'));
  return parts.map((part, index) =>
    index % 2 === 1 ? (
      // biome-ignore lint/suspicious/noArrayIndexKey: le parti non cambiano mai posto
      <mark key={index}>{part}</mark>
    ) : (
      part
    ),
  );
}

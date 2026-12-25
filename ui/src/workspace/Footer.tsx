import { useMessages } from '../i18n/language';
import { useHistoryState, useWorkspace } from './context';

/** Dove si è, a che punto è la lettura e quali tasti si possono usare. */
export function Footer() {
  const { footer, number } = useMessages();
  const { repository } = useWorkspace();
  const rowCount = useHistoryState((state) => state.rowCount);
  const isComplete = useHistoryState((state) => state.isComplete);
  const { layout } = repository;
  const folder = layout.kind === 'bare' ? layout.gitDir : layout.workTree;
  const describe = isComplete === true ? footer.commits : footer.reading;
  return (
    <footer className="flex items-center gap-5 overflow-hidden border-t border-line bg-panel px-3.5 text-xs whitespace-nowrap text-muted">
      <span className="min-w-0 truncate" title={folder}>
        {folder}
      </span>
      <span>{describe(number(rowCount))}</span>
      <span className="ml-auto flex gap-5 max-[1040px]:hidden">
        <Hint keys={['↑', '↓']} text={footer.move} />
        <Hint keys={['↵']} text={footer.open} />
        <Hint keys={['Esc']} text={footer.back} />
        <Hint keys={['/']} text={footer.search} />
      </span>
    </footer>
  );
}

function Hint(props: { readonly keys: readonly string[]; readonly text: string }) {
  return (
    <span>
      {props.keys.map((key) => (
        <kbd key={key} className="mr-1 rounded-[3px] border border-line px-1 font-sans">
          {key}
        </kbd>
      ))}
      {props.text}
    </span>
  );
}

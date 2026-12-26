import { type ReactNode, type RefObject, useId, useRef } from 'react';
import { rowsIn, useVisibleRows } from '../components/use-visible-rows';
import type { ChangedLines, LineCount } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { Messages } from '../i18n/messages';
import { useActions, useWorkspaceState } from '../workspace/context';
import { type FileMark, isSameFile, type ListedFile } from '../workspace/files';

const ROW_HEIGHT = 28;

type Tone = 'added' | 'removed' | 'changed';
const MARKS: Readonly<Record<FileMark, { readonly letter: string; readonly tone: Tone }>> = {
  added: { letter: 'A', tone: 'added' },
  modified: { letter: 'M', tone: 'changed' },
  deleted: { letter: 'D', tone: 'removed' },
  type_changed: { letter: 'T', tone: 'changed' },
  renamed: { letter: 'R', tone: 'changed' },
  copied: { letter: 'C', tone: 'added' },
  untracked: { letter: '?', tone: 'added' },
  both_modified: { letter: '!', tone: 'removed' },
  both_added: { letter: '!', tone: 'removed' },
  both_deleted: { letter: '!', tone: 'removed' },
  added_by_us: { letter: '!', tone: 'removed' },
  added_by_them: { letter: '!', tone: 'removed' },
  deleted_by_us: { letter: '!', tone: 'removed' },
  deleted_by_them: { letter: '!', tone: 'removed' },
};
const TONES: Readonly<Record<Tone, string>> = {
  added: 'text-added',
  removed: 'text-removed',
  changed: 'text-changed',
};

interface FileListProps {
  readonly title: string;
  readonly files: readonly ListedFile[];
  readonly lineCounts: ReadonlyMap<string, LineCount> | null;
  /** Pannello che scorre e contiene l'elenco. */
  readonly viewport: RefObject<HTMLElement | null>;
  /** Comandi che riguardano tutto l'elenco. */
  readonly commands?: ReactNode;
  /** Comandi di un file, che compaiono quando ci si passa sopra. */
  readonly commandsOf?: (file: ListedFile) => ReactNode;
}

/** Elenco di file di cui si possono aprire le differenze. */
export function FileList(props: FileListProps) {
  const { title, files, lineCounts, viewport, commands, commandsOf } = props;
  const messages = useMessages();
  const titleId = useId();
  const list = useRef<HTMLUListElement>(null);
  const range = useVisibleRows(viewport, list, { count: files.length, rowHeight: ROW_HEIGHT });
  const openFile = useWorkspaceState((state) => state.openFile);
  return (
    <section aria-labelledby={titleId}>
      <h2
        id={titleId}
        className="flex items-baseline gap-2 border-t border-line px-4 pt-2.5 pb-1.5 font-[650]"
      >
        {title}
        <span className="font-normal text-muted">{messages.number(files.length)}</span>
        {lineCounts !== null && (
          <span className="ml-auto flex gap-2 font-normal">
            <Counts lines={totalOf(lineCounts)} />
          </span>
        )}
        {commands !== undefined && (
          <span className="ml-auto flex gap-3 font-normal">{commands}</span>
        )}
      </h2>
      <ul ref={list} className="relative" style={{ height: files.length * ROW_HEIGHT }}>
        {rowsIn(range).map((index) => {
          const file = files[index];
          return (
            file !== undefined && (
              <li
                key={`${file.source.kind} ${file.path}`}
                className="file-row"
                aria-current={isSameFile(openFile, file)}
                style={{ top: index * ROW_HEIGHT }}
              >
                <FileButton file={file} />
                <LineCounts lines={lineCounts?.get(file.path)?.lines ?? null} />
                {commandsOf !== undefined && (
                  <span className="file-commands">{commandsOf(file)}</span>
                )}
              </li>
            )
          );
        })}
      </ul>
    </section>
  );
}

function FileButton(props: { readonly file: ListedFile }) {
  const { file } = props;
  const messages = useMessages();
  const actions = useActions();
  const { letter, tone } = MARKS[file.mark];
  const start = file.path.lastIndexOf('/') + 1;
  return (
    <button
      type="button"
      title={describeFile(file, messages)}
      onClick={() => actions.openFile(file)}
      className="flex h-full min-w-0 flex-1 items-center gap-2 pl-4 text-left whitespace-nowrap"
    >
      <span className={`w-3 shrink-0 font-bold ${TONES[tone]}`} aria-hidden="true">
        {letter}
      </span>
      <span className="flex min-w-0 flex-1">
        <span className="min-w-0 shrink-60 truncate text-muted">{file.path.slice(0, start)}</span>
        <span className="min-w-0 truncate">{file.path.slice(start)}</span>
      </span>
    </button>
  );
}

function LineCounts(props: { readonly lines: ChangedLines | null }) {
  return props.lines !== null && <Counts lines={props.lines} />;
}

/** Per esempio "Rinominato: nuovo.txt (da vecchio.txt)". */
export function describeFile(file: ListedFile, messages: Messages): string {
  const { mark, path, previousPath } = file;
  const change = isConflict(mark) === true ? messages.conflicts[mark] : messages.changes[mark];
  const origin = previousPath === null ? '' : ` (${messages.renamedFrom(previousPath)})`;
  return `${change}: ${path}${origin}`;
}

function isConflict(mark: FileMark): mark is keyof Messages['conflicts'] {
  return MARKS[mark].letter === '!';
}

function Counts(props: { readonly lines: ChangedLines }) {
  const { added, removed } = props.lines;
  return (
    <>
      {(added > 0 || removed === 0) && (
        <span className="shrink-0 font-mono text-[12.5px] text-added">+{added}</span>
      )}
      {removed > 0 && (
        <span className="shrink-0 font-mono text-[12.5px] text-removed">−{removed}</span>
      )}
    </>
  );
}

function totalOf(counts: ReadonlyMap<string, LineCount>): ChangedLines {
  let [added, removed] = [0, 0];
  for (const { lines } of counts.values()) {
    added += lines?.added ?? 0;
    removed += lines?.removed ?? 0;
  }
  return { added, removed };
}

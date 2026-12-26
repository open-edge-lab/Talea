import { useCallback, useEffect, useMemo, useRef } from 'react';
import { Choice } from '../components/Choice';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import { ShortenedName } from '../components/ShortenedName';
import type { FileDifference } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useLoaded } from '../state/use-loaded';
import { usePreference } from '../state/use-preference';
import { useActions, useChanges, useWorkspace, useWorkspaceState } from '../workspace/context';
import type { ListedFile } from '../workspace/files';
import { blocksOf } from './blocks';
import { ChoiceBar } from './ChoiceBar';
import { Code } from './Code';
import { keysOf, type LineKey, toChosenLines } from './choice';
import { type Choosing, ChoosingContext, createChoosing } from './choosing';
import { readDifference } from './read-difference';

const LAYOUTS = ['unified', 'side_by_side'] as const;
export type DifferenceLayout = (typeof LAYOUTS)[number];

/** Che cosa è cambiato in un file. Sta al posto del grafo finché non si torna indietro. */
export function DifferenceView(props: { readonly file: ListedFile }) {
  const { file } = props;
  const { difference: messages, renamedFrom } = useMessages();
  const actions = useActions();
  const panel = useRef<HTMLElement>(null);
  const [layout, setLayout] = usePreference('difference.layout', LAYOUTS, 'unified');
  const value = useDifference(file);

  // Così le frecce scorrono subito il testo, senza doverci fare clic.
  useEffect(() => panel.current?.focus(), []);

  return (
    <section
      ref={panel}
      aria-label={messages.title}
      tabIndex={-1}
      className="absolute inset-0 flex flex-col bg-surface outline-none"
    >
      <header className="flex h-11 shrink-0 items-center gap-3 border-b border-line pr-2 pl-4">
        <h1 className="flex min-w-0 items-baseline gap-2 font-[650]" title={file.path}>
          <ShortenedName name={file.path} />
          {file.previousPath !== null && (
            <span className="truncate font-normal text-muted">
              {renamedFrom(file.previousPath)}
            </span>
          )}
        </h1>
        <div className="ml-auto flex shrink-0 items-center gap-2">
          <Choice
            label={messages.display}
            options={[
              { value: 'unified', label: messages.unified },
              { value: 'side_by_side', label: messages.sideBySide },
            ]}
            value={layout}
            onChange={setLayout}
          />
          <button
            type="button"
            className="tool"
            title={messages.fileHistoryHint}
            onClick={() => actions.showFileHistory(file.path)}
          >
            <Icon name="history" />
            {messages.fileHistory}
          </button>
          <button type="button" className="tool" onClick={actions.closeFile}>
            <Icon name="close" />
            {messages.back}
          </button>
        </div>
      </header>
      {value.kind === 'loading' && <p className="appear-late p-4 text-muted">{messages.loading}</p>}
      {value.kind === 'failed' && (
        <div className="p-4">
          <FailureNotice failure={value.failure} />
        </div>
      )}
      {value.kind === 'ready' && <Content difference={value.value} file={file} layout={layout} />}
    </section>
  );
}

function Content(props: {
  readonly difference: FileDifference;
  readonly file: ListedFile;
  readonly layout: DifferenceLayout;
}) {
  const { difference: messages } = useMessages();
  const { difference, file, layout } = props;
  switch (difference.kind) {
    case 'text':
      return <Lines difference={difference} file={file} layout={layout} />;
    case 'binary':
      return <p className="p-4 text-muted">{messages.binary}</p>;
    case 'too_large':
      return <p className="p-4 text-muted">{messages.tooLarge}</p>;
    case 'same_content': {
      // In un conflitto vuol dire che nel file c'è ancora la versione dell'ultimo commit.
      const isConflict = file.source.kind === 'conflicted';
      const text = isConflict === true ? messages.sameAsLast : messages.sameContent;
      return <p className="p-4 text-muted">{text}</p>;
    }
  }
}

/** Righe del file; nelle modifiche locali se ne possono scegliere alcune. */
function Lines(props: {
  readonly difference: Extract<FileDifference, { kind: 'text' }>;
  readonly file: ListedFile;
  readonly layout: DifferenceLayout;
}) {
  const { difference, file, layout } = props;
  const { parts, version } = difference;
  const blocks = useMemo(() => blocksOf(parts), [parts]);
  const choosing = useChoosing(
    useMemo(() => blocks.flatMap(keysOf), [blocks]),
    file,
    version,
  );
  const { path } = file;
  return (
    <ChoosingContext value={choosing}>
      <Code key={path} difference={difference} blocks={blocks} path={path} layout={layout} />
      {choosing !== null && <ChoiceBar file={file} choosing={choosing} />}
    </ChoosingContext>
  );
}

/** Scelta di righe, che riparte da zero quando la differenza cambia. */
function useChoosing(
  all: readonly LineKey[],
  file: ListedFile,
  version: string | null,
): Choosing | null {
  const changes = useChanges();
  return useMemo(() => {
    if (version === null) {
      return null;
    }
    const choiceOf = (keys: readonly LineKey[]) => ({ file, lines: toChosenLines(keys), version });
    return createChoosing(
      all,
      file.source.kind === 'staged'
        ? { move: (keys) => void changes.unstageLines(choiceOf(keys)), discard: null }
        : {
            move: (keys) => void changes.stageLines(choiceOf(keys)),
            discard: (keys) => void changes.discardLines(choiceOf(keys)),
          },
    );
  }, [all, file, version, changes]);
}

/** Ciò che un commit ha cambiato non varia più; i file di lavoro si rileggono a ogni novità. */
function useDifference(file: ListedFile) {
  const { transport, repository } = useWorkspace();
  const refreshes = useWorkspaceState((state) => state.refreshes);
  const load = useCallback(
    () => readDifference(transport, repository.id, file),
    [transport, repository, file],
  );
  const version = file.source.kind === 'commit' ? 0 : refreshes;
  return useLoaded(load, { subject: file, version });
}

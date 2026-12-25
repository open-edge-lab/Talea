import { useCallback, useEffect, useRef } from 'react';
import { Choice } from '../components/Choice';
import { FailureNotice } from '../components/FailureNotice';
import { Icon } from '../components/Icon';
import { ShortenedName } from '../components/ShortenedName';
import type { FileDifference } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useLoaded } from '../state/use-loaded';
import { usePreference } from '../state/use-preference';
import { useActions, useWorkspace, useWorkspaceState } from '../workspace/context';
import type { ListedFile } from '../workspace/files';
import { Code } from './Code';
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
      {value.kind === 'ready' && (
        <Content difference={value.value} path={file.path} layout={layout} />
      )}
    </section>
  );
}

function Content(props: {
  readonly difference: FileDifference;
  readonly path: string;
  readonly layout: DifferenceLayout;
}) {
  const { difference: messages } = useMessages();
  const { difference, path, layout } = props;
  switch (difference.kind) {
    case 'text':
      return <Code key={path} difference={difference} path={path} layout={layout} />;
    case 'binary':
      return <p className="p-4 text-muted">{messages.binary}</p>;
    case 'too_large':
      return <p className="p-4 text-muted">{messages.tooLarge}</p>;
    case 'same_content':
      return <p className="p-4 text-muted">{messages.sameContent}</p>;
  }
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

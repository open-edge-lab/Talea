import { useStore } from 'zustand';
import { useMessages } from '../i18n/language';
import { useChanges } from '../workspace/context';
import type { ListedFile } from '../workspace/files';
import type { Choosing } from './choosing';

/** Che cosa si può fare con le righe scelte o, se non ce ne sono, con il file intero. */
export function ChoiceBar(props: { readonly file: ListedFile; readonly choosing: Choosing }) {
  const { file, choosing } = props;
  const { files, lines: messages } = useMessages().changing;
  const changes = useChanges();
  const chosen = useStore(choosing.state, (state) => state.chosen);
  const { move, discard, clear } = choosing;
  if (chosen.size === 0) {
    return (
      <footer className="choice-bar">
        <span className="mr-auto min-w-0 truncate text-muted">{messages.hint}</span>
        {discard !== null && (
          <button type="button" onClick={() => void changes.discard([file])} className="button">
            {files.discard}
          </button>
        )}
        <button
          type="button"
          onClick={() => void (discard === null ? changes.unstage([file]) : changes.stage([file]))}
          className="button"
        >
          {discard === null ? messages.unstageFile : messages.stageFile}
        </button>
      </footer>
    );
  }
  const keys = [...chosen];
  return (
    <footer className="choice-bar">
      <strong role="status" className="mr-auto font-semibold">
        {messages.chosen(keys.length)}
      </strong>
      <button type="button" onClick={clear} className="button">
        {messages.clear}
      </button>
      {discard !== null && (
        <button type="button" onClick={() => discard(keys)} className="button">
          {messages.discard}
        </button>
      )}
      <button type="button" onClick={() => move(keys)} className="button button-primary">
        {discard === null ? files.unstage : files.stage}
      </button>
    </footer>
  );
}

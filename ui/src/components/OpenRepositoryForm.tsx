import { open as openFolderDialog } from '@tauri-apps/plugin-dialog';
import { type FormEvent, useId, useState } from 'react';
import { useMessages } from '../i18n/language';
import type { OpeningState } from '../state/repository-store';
import type { Shell } from '../transport/session';
import { FailureNotice } from './FailureNotice';

interface OpenRepositoryFormProps {
  readonly shell: Shell;
  readonly opening: OpeningState;
  readonly onOpen: (path: string) => void;
}

/** Scelta della cartella: scritta a mano ovunque, con il selettore di sistema sul desktop. */
export function OpenRepositoryForm(props: OpenRepositoryFormProps) {
  const { shell, opening, onOpen } = props;
  const { open: messages } = useMessages();
  const inputId = useId();
  const [path, setPath] = useState('');
  const isOpening = opening.kind === 'opening';

  const submit = (event: FormEvent) => {
    event.preventDefault();
    onOpen(path.trim());
  };

  const chooseFolder = async () => {
    const chosen = await openFolderDialog({ directory: true });
    if (chosen !== null) {
      setPath(chosen);
      onOpen(chosen);
    }
  };

  return (
    <form onSubmit={submit} className="flex flex-col gap-2">
      <label htmlFor={inputId} className="font-semibold">
        {messages.label}
      </label>
      <div className="flex gap-2">
        <input
          id={inputId}
          value={path}
          onChange={(event) => setPath(event.target.value)}
          placeholder={messages.placeholder}
          spellCheck={false}
          autoComplete="off"
          required
          className="field flex-1"
        />
        <button type="submit" disabled={isOpening} className="button button-primary">
          {isOpening === true ? messages.opening : messages.submit}
        </button>
        {shell === 'desktop' && (
          <button
            type="button"
            disabled={isOpening}
            onClick={() => void chooseFolder()}
            className="button"
          >
            {messages.chooseFolder}
          </button>
        )}
      </div>
      {opening.kind === 'failed' && <FailureNotice failure={opening.failure} />}
    </form>
  );
}

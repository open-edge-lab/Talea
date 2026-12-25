import { open as openFolderDialog } from '@tauri-apps/plugin-dialog';
import { type FormEvent, useId, useState } from 'react';
import { useMessages } from '../i18n/language';
import type { Shell } from '../transport/session';

interface OpenRepositoryFormProps {
  readonly shell: Shell;
  readonly isOpening: boolean;
  readonly onOpen: (path: string) => void;
}

/** Scelta della cartella: scritta a mano ovunque, con il selettore di sistema sul desktop. */
export function OpenRepositoryForm(props: OpenRepositoryFormProps) {
  const messages = useMessages();
  const inputId = useId();
  const [path, setPath] = useState('');

  const submit = (event: FormEvent) => {
    event.preventDefault();
    props.onOpen(path.trim());
  };

  const chooseFolder = async () => {
    const chosen = await openFolderDialog({ directory: true });
    if (chosen !== null) {
      setPath(chosen);
      props.onOpen(chosen);
    }
  };

  return (
    <form onSubmit={submit} className="flex flex-col gap-2">
      <label htmlFor={inputId} className="text-sm font-medium">
        {messages.open.label}
      </label>
      <div className="flex gap-2">
        <input
          id={inputId}
          value={path}
          onChange={(event) => setPath(event.target.value)}
          placeholder={messages.open.placeholder}
          spellCheck={false}
          autoComplete="off"
          required
          className="min-w-0 flex-1 rounded-md border border-line bg-field px-3 py-2 font-mono text-sm"
        />
        <button type="submit" disabled={props.isOpening} className="button button-primary">
          {props.isOpening === true ? messages.open.opening : messages.open.submit}
        </button>
        {props.shell === 'desktop' && (
          <button
            type="button"
            disabled={props.isOpening}
            onClick={() => void chooseFolder()}
            className="button"
          >
            {messages.open.chooseFolder}
          </button>
        )}
      </div>
    </form>
  );
}

import { isTauri } from '@tauri-apps/api/core';
import { open as openFolderDialog } from '@tauri-apps/plugin-dialog';
import { useState } from 'react';
import { useMessages } from '../i18n/language';
import { Field, textOf } from './NameField';
import { QuestionForm } from './QuestionForm';
import type { OpenQuestion, Question } from './question';

type Asked<K extends Question['kind']> = {
  readonly question: Extract<Question, { kind: K }>;
  readonly close: OpenQuestion['close'];
};

/** Dove aprire un branch, oltre alla cartella in cui si lavora. */
export function NewFolderQuestion({ question, close }: Asked<'new_folder'>) {
  const { newFolder } = useMessages().changing.questions;
  const [folder, setFolder] = useState(question.proposal);

  const chooseParent = async () => {
    const parent = await openFolderDialog({ directory: true });
    if (parent !== null) {
      const separator = parent.includes('\\') === true ? '\\' : '/';
      const name = question.proposal.split(/[\\/]/).at(-1) ?? '';
      setFolder(`${parent}${separator}${name}`);
    }
  };

  return (
    <QuestionForm
      title={newFolder.title(question.branch)}
      yes={newFolder.yes}
      no={newFolder.no}
      onConfirm={(form) => question.confirm(textOf(form, 'folder').trim())}
      onClose={close}
    >
      <p>{newFolder.explanation}</p>
      <Field label={newFolder.folder}>
        <input
          name="folder"
          value={folder}
          onChange={(event) => setFolder(event.target.value)}
          required
          autoComplete="off"
          spellCheck={false}
          className="field"
        />
      </Field>
      {isTauri() === true && (
        <button
          type="button"
          onClick={() => void chooseParent()}
          className="button justify-self-start"
        >
          {newFolder.choose}
        </button>
      )}
    </QuestionForm>
  );
}

export function RemoveFolderQuestion({ question, close }: Asked<'remove_folder'>) {
  const { removeFolder } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={removeFolder.title}
      yes={removeFolder.yes}
      no={removeFolder.no}
      isDangerous
      onConfirm={question.confirm}
      onClose={close}
    >
      <p className="wrap-anywhere">{question.folder}</p>
      <p>{removeFolder.explanation}</p>
    </QuestionForm>
  );
}

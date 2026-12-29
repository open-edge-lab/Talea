import { open as openFolderDialog } from '@tauri-apps/plugin-dialog';
import { type ReactNode, useCallback, useState } from 'react';
import { useKnownAccounts } from '../accounts/accounts';
import { FailureNotice } from '../components/FailureNotice';
import { Refusal } from '../components/Refusal';
import { useMessages } from '../i18n/language';
import { Field } from '../questions/NameField';
import { addressProblem } from '../remotes/addresses';
import { folderAround, insideFolder, nameFromAddress } from '../state/folders';
import { useLoaded } from '../state/use-loaded';
import type { Shell } from '../transport/session';
import type { Failure, Transport } from '../transport/transport';
import { ConnectToChoose, ProjectList } from './ProjectList';
import { looksLikeAddress, matching, type OwnProject, useProjects } from './use-projects';

/** Che cosa clonare, e dove. */
export function CloneForm(props: {
  readonly titleId: string;
  readonly transport: Transport;
  readonly shell: Shell;
  readonly isRunning: boolean;
  readonly failure: Failure | null;
  readonly onStart: (address: string, folder: string) => void;
  /** Interrompe se sta scaricando, altrimenti chiude. */
  readonly onLeave: () => void;
  readonly children: ReactNode;
}) {
  const { titleId, transport, shell, isRunning, failure, onStart, onLeave, children } = props;
  const { cloning, remotes } = useMessages();
  const { address: addresses } = remotes.settings;
  const accounts = useKnownAccounts();
  const own = useProjects();
  const [written, setWritten] = useState('');
  const [chosen, setChosen] = useState<OwnProject | null>(null);
  // Con un account collegato ciò che si scrive può essere il nome di un progetto da cercare.
  const isSearching = accounts.length > 0 && looksLikeAddress(written) === false;
  const typedAddress = isSearching === true ? '' : written;
  const address = chosen?.address ?? typedAddress;
  // Finché l'utente non li scrive, la cartella è quella dell'ultimo repository e il nome quello del progetto.
  const [writtenParent, setParent] = useState<string | null>(null);
  const [writtenName, setName] = useState<string | null>(null);
  const lastFolder = useLastFolder(transport);
  const parent = writtenParent ?? lastFolder;
  const name = writtenName ?? nameFromAddress(address);
  const problem = addressProblem(address);
  const isShown = problem === 'invalid';
  const place = parent.trim() === '' || name.trim() === '' ? null : insideFolder(parent, name);

  const chooseParent = async () => {
    const chosen = await openFolderDialog({ directory: true, defaultPath: parent });
    if (chosen !== null) {
      setParent(chosen);
    }
  };

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        onStart(address.trim(), insideFolder(parent.trim(), name.trim()));
      }}
      className="grid gap-3"
    >
      <h2 id={titleId} className="text-[16.5px] leading-[1.3] font-[650]">
        {cloning.title}
      </h2>
      <GitWarning transport={transport} />
      <fieldset disabled={isRunning} className="contents">
        <Field label={accounts.length > 0 ? cloning.projectOrAddress : cloning.address}>
          <input
            name="address"
            value={written}
            onChange={(event) => {
              setWritten(event.target.value);
              setChosen(null);
            }}
            ref={(input) =>
              input?.setCustomValidity(isShown === true ? addresses.problems.invalid : '')
            }
            // biome-ignore lint/a11y/noAutofocus: il dialogo si apre per scrivere qui
            autoFocus
            required={chosen === null}
            placeholder={accounts.length > 0 ? cloning.searchExample : addresses.example}
            aria-invalid={isShown}
            autoComplete="off"
            spellCheck={false}
            className="field"
          />
          {isShown === true && <span className="text-removed">{addresses.problems.invalid}</span>}
        </Field>
        {accounts.length === 0 && <ConnectToChoose />}
        {isSearching === true && (
          <ProjectList
            own={own}
            found={matching(own.projects, written)}
            chosen={chosen}
            onChoose={setChosen}
          />
        )}
        <div className="grid grid-cols-[2fr_1fr] gap-2">
          <Field label={cloning.parent}>
            <input
              name="parent"
              value={parent}
              onChange={(event) => setParent(event.target.value)}
              required
              placeholder={cloning.parentExample}
              autoComplete="off"
              spellCheck={false}
              className="field"
            />
          </Field>
          <Field label={cloning.name}>
            <input
              name="name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              required
              autoComplete="off"
              spellCheck={false}
              className="field"
            />
          </Field>
        </div>
        {shell === 'desktop' && (
          <button
            type="button"
            onClick={() => void chooseParent()}
            className="button justify-self-start"
          >
            {cloning.choose}
          </button>
        )}
      </fieldset>
      {place !== null && <p className="text-muted wrap-anywhere">{cloning.place(place)}</p>}
      {children}
      {failure !== null && <CloneFailure failure={failure} />}
      <div className="mt-1.5 flex justify-end gap-2">
        <button type="button" onClick={onLeave} className="button">
          {isRunning === true ? cloning.interrupt : cloning.no}
        </button>
        <button
          type="submit"
          disabled={isRunning === true || (isSearching === true && chosen === null)}
          className="button button-primary"
        >
          {cloning.yes}
        </button>
      </div>
    </form>
  );
}

/** Cartella che contiene l'ultimo repository aperto: di solito stanno tutti insieme. */
function useLastFolder(transport: Transport): string {
  const load = useCallback(() => transport.call('repo.recent', {}), [transport]);
  const recent = useLoaded(load, { subject: transport, version: 0 });
  const last = recent.kind === 'ready' ? recent.value[0] : undefined;
  return last === undefined ? '' : folderAround(last.path);
}

/** Un server malevolo può sfruttare le falle note di un git vecchio. */
function GitWarning(props: { readonly transport: Transport }) {
  const { transport } = props;
  const { cloning } = useMessages();
  const load = useCallback(() => transport.call('app.info', {}), [transport]);
  const info = useLoaded(load, { subject: transport, version: 0 });
  if (info.kind !== 'ready' || info.value.git.kind !== 'available') {
    return null;
  }
  const { version, danger } = info.value.git;
  return danger === null ? null : (
    <p className="notice notice-warning">{cloning.danger(version)}</p>
  );
}

function CloneFailure(props: { readonly failure: Failure }) {
  const { failure } = props;
  const { cloning } = useMessages();
  if (failure.kind === 'engine' && failure.error.code === 'repository_busy') {
    return <Refusal summary={cloning.busy} output="" />;
  }
  return <FailureNotice failure={failure} />;
}

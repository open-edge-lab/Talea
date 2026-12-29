import { useEffect, useState } from 'react';
import { useAccounts, useKnownAccounts } from '../accounts/accounts';
import type { ConnectedAccount, Project, ProjectPage } from '../generated/api';
import type { Failure, Result, Transport } from '../transport/transport';

/** Oltre, chi cerca fa prima a incollare l'indirizzo. */
const MOST_PAGES = 10;

/** Un progetto, e il server su cui si trova. */
export interface OwnProject extends Project {
  readonly server: string;
}

export interface OwnProjects {
  /** Dal più recente. Crescono man mano che arrivano. */
  readonly projects: readonly OwnProject[];
  readonly isLoading: boolean;
  readonly failure: Failure | null;
}

const NOTHING: OwnProjects = { projects: [], isLoading: false, failure: null };

/** I progetti degli account collegati, fra cui scegliere che cosa clonare. */
export function useProjects(): OwnProjects {
  const { transport, refresh } = useAccounts();
  const accounts = useKnownAccounts();
  // Finché sono gli stessi, l'elenco non va richiesto.
  const servers = accounts.filter(isUsable).map(({ server }) => server);
  const subject = servers.join(' ');
  const [found, setFound] = useState<OwnProjects>(NOTHING);

  useEffect(() => {
    if (subject === '') {
      setFound(NOTHING);
      return;
    }
    let isCurrent = true;
    const show = (change: (former: OwnProjects) => OwnProjects) => {
      if (isCurrent === true) {
        setFound(change);
      }
    };
    setFound({ ...NOTHING, isLoading: true });
    const load = async () => {
      const failures = await Promise.all(
        subject.split(' ').map((server) =>
          loadAll(
            transport,
            server,
            () => isCurrent,
            (projects) =>
              show((former) => ({
                ...former,
                projects: byDate([...former.projects, ...projects]),
              })),
          ),
        ),
      );
      const failure = failures.find((failed) => failed !== null) ?? null;
      show((former) => ({ ...former, isLoading: false, failure }));
      if (isRefusal(failure) === true) {
        // Ora si sa che uno non vale più.
        refresh();
      }
    };
    void load();
    return () => {
      isCurrent = false;
    };
  }, [subject, transport, refresh]);

  return found;
}

function isUsable({ state }: ConnectedAccount): boolean {
  return state !== 'not_accepted';
}

function isRefusal(failure: Failure | null): boolean {
  return failure?.kind === 'engine' && failure.error.code === 'account_not_accepted';
}

/** Chiede una parte alla volta. Restituisce il motivo per cui si è fermato prima della fine. */
async function loadAll(
  transport: Transport,
  server: string,
  isWanted: () => boolean,
  onProjects: (projects: readonly OwnProject[]) => void,
): Promise<Failure | null> {
  let after: string | null = null;
  for (let page = 0; page < MOST_PAGES && isWanted() === true; page += 1) {
    const result: Result<ProjectPage> = await transport.call('project.list', { server, after });
    if (result.ok === false) {
      return result.failure;
    }
    onProjects(result.value.projects.map((project) => ({ ...project, server })));
    after = result.value.next;
    if (after === null) {
      return null;
    }
  }
  return null;
}

function byDate(projects: readonly OwnProject[]): readonly OwnProject[] {
  return [...projects].sort((one, other) => (other.changedAt ?? 0) - (one.changedAt ?? 0));
}

/** Vero se ciò che ha scritto l'utente è un indirizzo, o una cartella, e non il nome di un progetto. */
export function looksLikeAddress(text: string): boolean {
  return /[:\\]|^[/.~]/.test(text.trim());
}

/** Progetti il cui posto, o la cui descrizione, contiene ogni parola cercata. */
export function matching(projects: readonly OwnProject[], searched: string): readonly OwnProject[] {
  const words = searched.toLowerCase().split(/\s+/).filter(Boolean);
  return projects.filter(({ path, description }) => {
    const text = `${path} ${description}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

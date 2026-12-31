import type { Question } from '../questions/question';
import type { WorkspaceParts } from '../workspace/workspace-state';

/**
 * Da chiamare prima di registrare dei conflitti risolti. Se in uno si è deciso o scritto altro, e non lo si è salvato,
 * chiede se lasciarlo fuori: nel commit andrebbe ciò che c'è nel file. Vero se si può andare avanti.
 */
export function createUnsavedCheck(
  { transport, repository, state, drafts }: WorkspaceParts,
  ask: (question: Question) => Promise<boolean>,
): () => Promise<boolean> {
  /** Le versioni possono essere cambiate, per esempio passando a un altro commit di un rebase: allora non conta più. */
  async function isStillThere(path: string, source: string): Promise<boolean> {
    const read = await transport.call('conflict.read', { repository: repository.id, path });
    return read.ok === false || (read.value.kind === 'text' && read.value.source === source);
  }

  return async () => {
    // Appena salvato l'ultimo file si può già andare avanti: la risposta può arrivare dopo.
    await drafts.whenTracked();
    const { status } = state.getState();
    const resolved = status?.kind === 'ready' ? status.value.resolved : [];
    const files: string[] = [];
    for (const { path, source } of drafts.unsaved()) {
      const isResolved = resolved.some((file) => file.path === path);
      if (isResolved === true && (await isStillThere(path, source)) === true) {
        files.push(path);
      }
    }
    const [first] = files;
    if (first === undefined || (await ask({ kind: 'leave_drafts', files })) === true) {
      return true;
    }
    state.setState({ opened: { kind: 'conflict', path: first } });
    return false;
  };
}

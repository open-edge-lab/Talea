import type { Changing } from '../changes/changing';
import type { NetworkQuestion, QuestionAnswer } from '../generated/api';
import type { WorkspaceParts } from '../workspace/workspace-state';

/** Ogni quanto si chiede a che punto è. La domanda non avvia nessun comando. */
const PAUSE_MS = 250;

/** Pulsante che ha cominciato, e che mostra come procede. */
export type NetworkButton = 'receive' | 'send';

/** Esegue un'operazione in rete: ne mostra l'avanzamento, e fa all'utente le domande del server. */
export type OverNetwork = <T>(button: NetworkButton, work: () => Promise<T>) => Promise<T>;

export function createNetwork(parts: WorkspaceParts, changing: Changing): OverNetwork {
  const { transport, repository } = parts;
  const { changes } = changing;

  async function answer(question: number, given: QuestionAnswer): Promise<void> {
    await transport.call('network.answer', { repository: repository.id, question, answer: given });
  }

  /** Mostra una domanda finché ha senso. Restituisce come toglierla. */
  function show(question: NetworkQuestion): () => void {
    const confirm = async (given: QuestionAnswer) => {
      await answer(question.id, given);
      return null;
    };
    const asked = changing.ask({ kind: 'network', about: question.about, confirm });
    const open = changes.getState().question;
    void asked.then((isAnswered) => {
      if (isAnswered === false) {
        void answer(question.id, { kind: 'refused' });
      }
    });
    return () => {
      if (changes.getState().question === open) {
        open?.close(false);
      }
    };
  }

  /** Segue il lavoro in corso. Restituisce come smettere. */
  function follow(button: NetworkButton): () => void {
    let isOver = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let shown: { readonly id: number; readonly remove: () => void } | null = null;
    const read = async () => {
      const news = await transport.call('network.read', { repository: repository.id });
      if (isOver === true) {
        return;
      }
      if (news.ok === true) {
        const { transfer = null, question = null } = news.value ?? {};
        changes.setState({ network: { button, transfer } });
        if (question?.id !== shown?.id) {
          shown?.remove();
          shown = question === null ? null : { id: question.id, remove: show(question) };
        }
      }
      timer = setTimeout(() => void read(), PAUSE_MS);
    };
    changes.setState({ network: { button, transfer: null }, notice: null });
    timer = setTimeout(() => void read(), PAUSE_MS);
    return () => {
      isOver = true;
      clearTimeout(timer);
      shown?.remove();
      changes.setState({ network: null });
    };
  }

  return async (button, work) => {
    const stop = follow(button);
    try {
      return await work();
    } finally {
      stop();
    }
  };
}

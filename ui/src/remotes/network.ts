import type { Changing } from '../changes/changing';
import type { NetworkQuestion, QuestionAnswer } from '../generated/api';
import type { WorkspaceParts } from '../workspace/workspace-state';
import { followActivity } from './activity';

/** Pulsante che ha cominciato, e che mostra come procede. */
export type NetworkButton = 'receive' | 'send';

/** Esegue un'operazione in rete: ne mostra l'avanzamento, e fa all'utente le domande del server. */
export type OverNetwork = <T>(
  button: NetworkButton,
  work: () => Promise<T>,
  options?: {
    /** Vero se spesso la rete non serve: allora si vede solo quando comincia davvero. */
    readonly isQuiet?: boolean;
  },
) => Promise<T>;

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
  function follow(button: NetworkButton, isQuiet: boolean): () => void {
    let shown: { readonly id: number; readonly remove: () => void } | null = null;
    if (isQuiet === false) {
      changes.setState({ network: { button, transfer: null }, notice: null });
    }
    const stop = followActivity(transport, repository.id, (activity) => {
      if (isQuiet === true && activity === null) {
        return;
      }
      const { transfer = null, question = null } = activity ?? {};
      changes.setState({ network: { button, transfer } });
      if (question?.id !== shown?.id) {
        shown?.remove();
        shown = question === null ? null : { id: question.id, remove: show(question) };
      }
    });
    return () => {
      stop();
      shown?.remove();
      changes.setState({ network: null });
    };
  }

  return async (button, work, { isQuiet = false } = {}) => {
    // Un altro lavoro in corso ha già chi lo segue, e il motore li mette in fila.
    if (isQuiet === true && changes.getState().network !== null) {
      return work();
    }
    const stop = follow(button, isQuiet);
    try {
      return await work();
    } finally {
      stop();
    }
  };
}

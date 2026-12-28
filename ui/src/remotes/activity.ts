import type { NetworkActivity } from '../generated/api';
import type { Transport } from '../transport/transport';

/** Ogni quanto si chiede a che punto è. La domanda non avvia nessun comando. */
const PAUSE_MS = 250;

/**
 * Segue il lavoro in rete di un repository, o del clone in corso se manca. `onNews` riceve `null` se non c'è nulla in
 * corso. Restituisce come smettere.
 */
export function followActivity(
  transport: Transport,
  repository: string | null,
  onNews: (activity: NetworkActivity | null) => void,
): () => void {
  let isOver = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const read = async () => {
    const news = await transport.call('network.read', { repository });
    if (isOver === true) {
      return;
    }
    if (news.ok === true) {
      onNews(news.value);
    }
    timer = setTimeout(() => void read(), PAUSE_MS);
  };
  timer = setTimeout(() => void read(), PAUSE_MS);
  return () => {
    isOver = true;
    clearTimeout(timer);
  };
}

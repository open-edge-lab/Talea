import { useEffect, useState } from 'react';
import type { LoggedCommand } from '../generated/api';
import type { Failure } from '../transport/transport';
import { useWorkspace } from '../workspace/context';
import { withNews } from './command-log';

/** Ogni quanto si chiedono le novità. La domanda non avvia nessun comando. */
const PAUSE_MS = 1000;

interface CommandLog {
  readonly commands: readonly LoggedCommand[];
  readonly failure: Failure | null;
}

/** Comandi eseguiti sul repository aperto, aggiornati finché qualcuno li guarda. */
export function useCommandLog(): CommandLog {
  const { transport, repository } = useWorkspace();
  const [log, setLog] = useState<CommandLog>({ commands: [], failure: null });

  useEffect(() => {
    const closing = new AbortController();
    let revision = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const read = async () => {
      const news = await transport.call('commands.read', {
        repository: repository.id,
        after: revision,
      });
      if (closing.signal.aborted === true) {
        return;
      }
      if (news.ok === false) {
        setLog(({ commands }) => ({ commands, failure: news.failure }));
        return;
      }
      const { commands: added } = news.value;
      revision = news.value.revision;
      // Se non è successo nulla non si ridisegna nulla.
      setLog((known) =>
        added.length === 0 && known.failure === null
          ? known
          : { commands: withNews(known.commands, added), failure: null },
      );
    };
    const follow = async () => {
      if (document.visibilityState === 'visible') {
        await read();
      }
      if (closing.signal.aborted === false) {
        timer = setTimeout(() => void follow(), PAUSE_MS);
      }
    };
    void follow();
    return () => {
      closing.abort();
      clearTimeout(timer);
    };
  }, [transport, repository.id]);

  return log;
}

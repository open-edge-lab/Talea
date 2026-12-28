import { useRef, useState } from 'react';
import type { Cloned, NetworkActivity, QuestionAnswer } from '../generated/api';
import { followActivity } from '../remotes/activity';
import type { Result, Transport } from '../transport/transport';

/** Un clone, dall'inizio alla fine. */
export interface CloneRun {
  /** `null` se non se ne sta facendo nessuno. */
  readonly activity: NetworkActivity | 'starting' | null;
  readonly start: (address: string, folder: string) => Promise<Result<Cloned>>;
  readonly interrupt: () => void;
  readonly answer: (question: number, answer: QuestionAnswer) => Promise<void>;
}

export function useClone(transport: Transport): CloneRun {
  const [activity, setActivity] = useState<CloneRun['activity']>(null);
  const isWanted = useRef(true);
  return {
    activity,
    start: async (address, folder) => {
      setActivity('starting');
      isWanted.current = true;
      const stop = followActivity(transport, null, (news) => setActivity(news ?? 'starting'));
      try {
        return await transport.call('repo.clone', { address, folder });
      } finally {
        stop();
        setActivity(null);
      }
    },
    interrupt: () => {
      if (isWanted.current === true) {
        isWanted.current = false;
        void transport.call('network.interrupt', { repository: null });
      }
    },
    answer: async (question, answer) => {
      await transport.call('network.answer', { repository: null, question, answer });
    },
  };
}

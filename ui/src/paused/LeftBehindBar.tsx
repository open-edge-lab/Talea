import { Icon } from '../components/Icon';
import { useMessages } from '../i18n/language';
import { useChanges, useChangesState } from '../workspace/context';

/**
 * Striscia per le modifiche che Talea aveva messo da parte e che nessuno ha ancora rimesso a posto: di
 * solito perché si è chiusa a metà, o perché l'operazione che aspettavano è finita dal terminale.
 */
export function LeftBehindBar() {
  const leftBehind = useChangesState((state) => state.leftBehind);
  const { leftBehind: messages } = useMessages().changing.paused;
  const changes = useChanges();
  if (leftBehind === null) {
    return null;
  }
  const { stash } = leftBehind;
  return (
    <div className="paused">
      <div role="status" className="paused-state">
        <Icon name="warning" />
        <p className="min-w-0">{messages.explanation}</p>
      </div>
      <div className="paused-commands">
        <button
          type="button"
          onClick={() => void changes.leaveBehind(stash)}
          className="button h-7"
        >
          {messages.leave}
        </button>
        <button
          type="button"
          onClick={() => void changes.popStash(stash)}
          className="button button-primary h-7"
        >
          {messages.takeBack}
        </button>
      </div>
    </div>
  );
}

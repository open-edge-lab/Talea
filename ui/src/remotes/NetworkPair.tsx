import { Icon, type IconName } from '../components/Icon';
import type { Transfer } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { MenuEntries } from '../menus/menu-subject';
import { useChanges, useChangesState } from '../workspace/context';
import { MoreWays } from './MoreWays';
import type { NetworkButton } from './network';

/** Pulsante che parla con il remoto. Mentre lavora mostra a che punto è, e la freccia diventa "Interrompi". */
export function NetworkPair(props: {
  readonly button: NetworkButton;
  readonly icon: IconName;
  readonly label: string;
  readonly hint: string;
  /** Quanti commit aspettano, se ce ne sono. */
  readonly count: number;
  readonly isDisabled: boolean;
  readonly describe: (transfer: Transfer) => string;
  readonly onRun: () => void;
  /** Titolo e voci del menu accanto. */
  readonly more: string;
  readonly entries: MenuEntries;
}) {
  const { button, icon, label, hint, count, isDisabled, describe, onRun, more, entries } = props;
  const { remotes, bytes } = useMessages();
  const changes = useChanges();
  const network = useChangesState((state) => state.network);
  const isMine = network?.button === button;
  const transfer = isMine === true ? network.transfer : null;
  const percent = transfer?.percent ?? null;
  const progress = transfer === null ? label : describe(transfer);
  const received = transfer?.bytes ?? null;
  // Un'unione cominciata va fino in fondo.
  const canStop = isMine === true && transfer?.phase !== 'joining';
  return (
    <span className="pair" data-running={isMine} style={{ '--done': `${percent ?? 0}%` }}>
      <button
        type="button"
        title={received === null ? hint : `${progress}: ${bytes(received)}`}
        disabled={isDisabled === true || network !== null}
        onClick={onRun}
        className="tool"
      >
        <Icon name={icon} />
        <span className="max-[1040px]:sr-only">
          {percent === null ? progress : `${progress} ${percent}%`}
        </span>
        {count > 0 && isMine === false && <b className="font-[650]">{count}</b>}
      </button>
      {canStop === true && (
        <button
          type="button"
          title={remotes.interrupt}
          aria-label={remotes.interrupt}
          onClick={() => void changes.interruptNetwork()}
          className="tool px-1"
        >
          <Icon name="close" isSmall />
        </button>
      )}
      {isMine === false && <MoreWays title={more} entries={entries} />}
    </span>
  );
}

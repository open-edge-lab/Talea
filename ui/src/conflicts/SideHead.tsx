import { Icon } from '../components/Icon';
import type { ConflictSide } from '../generated/api';
import { useMessages } from '../i18n/language';

/** Di chi è una delle due versioni, con il colore che ha anche nel risultato. */
export function SideHead(props: {
  readonly side: ConflictSide;
  readonly name: string;
  readonly role: string;
  /** `null` se non c'è nulla da prendere. */
  readonly onTakeAll: (() => void) | null;
}) {
  const { side, name, role, onTakeAll } = props;
  const { conflictEditor: messages } = useMessages();
  return (
    <h2 data-side={side}>
      <Icon name="branch" />
      <strong title={name}>{name}</strong>
      <span className="text-muted">{role}</span>
      {onTakeAll !== null && (
        <button
          type="button"
          className="link ml-auto shrink-0"
          aria-label={messages.takeAllFrom(name)}
          title={messages.takeAllHint}
          onClick={onTakeAll}
        >
          {messages.takeAll}
        </button>
      )}
    </h2>
  );
}

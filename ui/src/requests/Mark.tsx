import { Icon, type IconName } from '../components/Icon';
import type { CheckState, ChecksState, Opinion } from '../generated/api';

type Tone = 'added' | 'removed' | 'changed' | 'muted';

const TONES: Readonly<Record<Tone, string>> = {
  added: 'text-added',
  removed: 'text-removed',
  changed: 'text-changed',
  muted: 'text-muted',
};

interface Look {
  readonly icon: IconName;
  readonly tone: Tone;
}

const CHECKS: Readonly<Record<ChecksState | CheckState, Look>> = {
  none: { icon: 'minus', tone: 'muted' },
  running: { icon: 'history', tone: 'changed' },
  passed: { icon: 'check', tone: 'added' },
  failed: { icon: 'close', tone: 'removed' },
  skipped: { icon: 'minus', tone: 'muted' },
};
const OPINIONS: Readonly<Record<Opinion, Look>> = {
  awaited: { icon: 'history', tone: 'muted' },
  approved: { icon: 'check', tone: 'added' },
  changes_requested: { icon: 'close', tone: 'removed' },
  commented: { icon: 'comment', tone: 'muted' },
};

/** Com'è andato un controllo. Il segno ha anche una forma sua: il colore da solo non basta a tutti. */
export function CheckMark(props: {
  readonly state: ChecksState | CheckState;
  /** Se non è già scritto accanto. */
  readonly label?: string;
}) {
  return <Mark look={CHECKS[props.state]} label={props.label} />;
}

export function OpinionMark(props: { readonly opinion: Opinion }) {
  return <Mark look={OPINIONS[props.opinion]} label={undefined} />;
}

function Mark(props: { readonly look: Look; readonly label: string | undefined }) {
  const { look, label } = props;
  return (
    <span title={label} className={`inline-grid shrink-0 stroke-2 ${TONES[look.tone]}`}>
      <Icon name={look.icon} isSmall />
      {label !== undefined && <span className="sr-only">{label}</span>}
    </span>
  );
}

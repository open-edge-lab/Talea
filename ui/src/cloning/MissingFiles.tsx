import { FailureNotice } from '../components/FailureNotice';
import { Refusal } from '../components/Refusal';
import type { Cloned } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { OpeningState } from '../state/repository-store';

/** La storia è arrivata tutta. Se manca qualche file lo si dice prima di aprirlo: sembrerebbero eliminati. */
export function MissingFiles(props: {
  readonly titleId: string;
  readonly cloned: Cloned;
  readonly opening: OpeningState;
  readonly onOpen: () => void;
}) {
  const { titleId, cloned, opening, onOpen } = props;
  const { missing } = useMessages().cloning;
  const { repository, files } = cloned;
  return (
    <div className="grid gap-3">
      <h2 id={titleId} className="text-[16.5px] leading-[1.3] font-[650] wrap-anywhere">
        {files.kind === 'written' ? repository.name : missing.title(repository.name)}
      </h2>
      {files.kind === 'interrupted' && <p>{missing.interrupted}</p>}
      {files.kind === 'missing' && <Refusal summary={missing.refused} output={files.reason} />}
      {files.kind !== 'written' && <p>{missing.hint}</p>}
      {opening.kind === 'failed' && <FailureNotice failure={opening.failure} />}
      <button
        type="button"
        disabled={opening.kind === 'opening'}
        onClick={onOpen}
        className="button button-primary justify-self-end"
      >
        {missing.open}
      </button>
    </div>
  );
}

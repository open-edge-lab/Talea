import { useMessages } from '../i18n/language';
import type { ListedFile } from '../workspace/files';
import { QuestionForm } from './QuestionForm';
import type { OpenQuestion, Question } from './question';

type Asked<K extends Question['kind']> = Extract<Question, { kind: K }>;

export function DiscardQuestion(props: {
  readonly question: Asked<'discard'>;
  readonly close: OpenQuestion['close'];
}) {
  const { files, confirm } = props.question;
  const { discard, recoverable } = useMessages().changing.questions;
  const [first] = files;
  return (
    <QuestionForm
      title={discard.title(files.length, first === undefined ? '' : nameOf(first))}
      yes={discard.yes}
      no={discard.no}
      isDangerous
      onConfirm={confirm}
      onClose={props.close}
    >
      <p>{discard[outcomeOf(files)]}</p>
      <p className="text-muted">{recoverable}</p>
    </QuestionForm>
  );
}

export function DiscardLinesQuestion(props: {
  readonly question: Asked<'discard_lines'>;
  readonly close: OpenQuestion['close'];
}) {
  const { lines, confirm } = props.question;
  const { discardLines, recoverable } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={discardLines.title(lines)}
      yes={discardLines.yes}
      no={discardLines.no}
      isDangerous
      onConfirm={confirm}
      onClose={props.close}
    >
      <p>{discardLines.explanation}</p>
      <p className="text-muted">{recoverable}</p>
    </QuestionForm>
  );
}

export function DiscardAllQuestion(props: {
  readonly question: Asked<'discard_all'>;
  readonly close: OpenQuestion['close'];
}) {
  const { files, confirm } = props.question;
  const { discardAll, recoverable } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={discardAll.title}
      yes={discardAll.yes}
      no={discardAll.no}
      isDangerous
      onConfirm={confirm}
      onClose={props.close}
    >
      <p>{discardAll.explanation(files)}</p>
      <p className="text-muted">{recoverable}</p>
    </QuestionForm>
  );
}

function nameOf({ path }: ListedFile): string {
  return path.slice(path.lastIndexOf('/') + 1);
}

/** Che fine fanno i file: quelli mai entrati in un commit li può restituire solo il cestino. */
function outcomeOf(files: readonly ListedFile[]): 'changed' | 'added' | 'mixed' {
  const added = files.filter(({ mark }) => mark === 'untracked' || mark === 'added').length;
  if (added === 0) {
    return 'changed';
  }
  return added === files.length ? 'added' : 'mixed';
}

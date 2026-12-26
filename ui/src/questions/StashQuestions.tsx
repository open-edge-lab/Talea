import { useMessages } from '../i18n/language';
import { QuestionForm } from './QuestionForm';
import type { OpenQuestion, Question } from './question';

type Asked<K extends Question['kind']> = {
  readonly question: Extract<Question, { kind: K }>;
  readonly close: OpenQuestion['close'];
};

/** Più di così non serve a decidere. */
const MOST_FILES = 8;

/** Modifiche locali che un'operazione sovrascriverebbe. */
export function InTheWayQuestion({ question, close }: Asked<'in_the_way'>) {
  const { inTheWay } = useMessages().changing.questions;
  const { files, confirm } = question;
  return (
    <QuestionForm
      title={inTheWay.title}
      yes={inTheWay.yes}
      no={inTheWay.no}
      onConfirm={confirm}
      onClose={close}
    >
      {files.length > 0 && (
        <>
          <p>{inTheWay.files}</p>
          <ul className="grid gap-1">
            {files.slice(0, MOST_FILES).map((file) => (
              <li
                key={file}
                className="rounded-sm bg-surface px-2 py-1 font-mono text-xs break-all"
              >
                {file}
              </li>
            ))}
          </ul>
          {files.length > MOST_FILES && (
            <p className="text-muted">{inTheWay.others(files.length - MOST_FILES)}</p>
          )}
        </>
      )}
      <p className="text-muted">{inTheWay.explanation}</p>
    </QuestionForm>
  );
}

export function DropStashQuestion({ question, close }: Asked<'drop_stash'>) {
  const { dropStash, recoverable } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={dropStash.title}
      yes={dropStash.yes}
      no={dropStash.no}
      isDangerous
      onConfirm={question.confirm}
      onClose={close}
    >
      <p className="wrap-anywhere">{question.message}</p>
      <p className="text-muted">{recoverable}</p>
    </QuestionForm>
  );
}

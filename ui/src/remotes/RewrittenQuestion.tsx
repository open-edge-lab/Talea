import { useMessages } from '../i18n/language';
import { QuestionForm } from '../questions/QuestionForm';
import type { OpenQuestion, Question } from '../questions/question';

/** Qualcuno ha riscritto il branch remoto: unendo tornerebbero i commit che ha tolto. */
export function RewrittenQuestion(props: {
  readonly question: Extract<Question, { kind: 'remote_rewritten' }>;
  readonly close: OpenQuestion['close'];
}) {
  const { question, close } = props;
  const { commits, own, merge } = question;
  const { rewritten } = useMessages().remotes.questions;
  return (
    <QuestionForm
      title={rewritten.title}
      yes={rewritten.yes(own)}
      no={rewritten.no}
      onClose={close}
    >
      <p>{rewritten.withdrawn(commits.length)}</p>
      <ul className="max-h-48 overflow-auto rounded-[5px] bg-panel py-1">
        {commits.map(({ commit, subject, author }) => (
          <li key={commit} className="flex gap-3 px-2.5 py-0.75">
            <span className="min-w-0 grow truncate" title={subject}>
              {subject}
            </span>
            <span className="shrink-0 text-muted">{author}</span>
          </li>
        ))}
      </ul>
      <p className="text-muted">{rewritten.hint(own)}</p>
      <button
        type="button"
        onClick={() => {
          close(false);
          merge();
        }}
        className="link justify-self-start"
      >
        {rewritten.merge}
      </button>
    </QuestionForm>
  );
}

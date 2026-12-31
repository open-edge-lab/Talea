import type { KnownEditor } from '../generated/api';
import { useMessages } from '../i18n/language';
import { nameOfHead } from '../paused/sides';
import { useWorkspaceState } from '../workspace/context';
import { QuestionForm } from './QuestionForm';
import type { OpenQuestion, Question } from './question';

/** Come si dice a git quale editor aprire. */
const EXAMPLE_COMMAND = 'git config --global core.editor "code --wait"';

type Asked<K extends Question['kind']> = {
  readonly question: Extract<Question, { kind: K }>;
  readonly close: OpenQuestion['close'];
};

export function RewritePublishedQuestion({ question, close }: Asked<'rewrite_published'>) {
  const { rewritePublished } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={rewritePublished.title}
      yes={rewritePublished.yes}
      no={rewritePublished.no}
      isDangerous
      onClose={close}
    >
      <p>{rewritePublished.explanation(question.commits)}</p>
    </QuestionForm>
  );
}

export function ResetHardQuestion({ question, close }: Asked<'reset_hard'>) {
  const { resetHard, rewritePublished, recoverable } = useMessages().changing.questions;
  const { commit, published } = question;
  const head = useWorkspaceState(({ references }) =>
    references.kind === 'ready' ? nameOfHead(references.value.head) : 'HEAD',
  );
  return (
    <QuestionForm
      title={resetHard.title(head, commit.slice(0, 7))}
      yes={resetHard.yes}
      no={resetHard.no}
      isDangerous
      onClose={close}
    >
      <p>{resetHard.explanation}</p>
      {published > 0 && <p>{rewritePublished.explanation(published)}</p>}
      <p className="text-muted">{recoverable}</p>
    </QuestionForm>
  );
}

export function AbandonPausedQuestion({ question, close }: Asked<'abandon_paused'>) {
  const { abandonPaused } = useMessages().changing.questions;
  const { abandon } = useMessages().changing.paused;
  return (
    <QuestionForm
      title={abandonPaused.title[question.paused]}
      yes={abandon[question.paused]}
      no={abandonPaused.no}
      isDangerous
      isFinal
      onClose={close}
    >
      <p>{abandonPaused.explanation(question.paused)}</p>
    </QuestionForm>
  );
}

export function SkipPausedQuestion({ close }: Asked<'skip_paused'>) {
  const { skipPaused } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={skipPaused.title}
      yes={skipPaused.yes}
      no={skipPaused.no}
      isDangerous
      isFinal
      onClose={close}
    >
      <p>{skipPaused.explanation}</p>
    </QuestionForm>
  );
}

export function LeaveDraftsQuestion({ question, close }: Asked<'leave_drafts'>) {
  const { leaveDrafts } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={leaveDrafts.title}
      yes={leaveDrafts.yes}
      no={leaveDrafts.no}
      isDangerous
      isFinal
      onClose={close}
    >
      <p>{leaveDrafts.explanation}</p>
      <ul className="grid gap-1">
        {question.files.map((file) => (
          <li key={file} className="rounded-sm bg-surface px-2 py-1 font-mono text-xs break-all">
            {file}
          </li>
        ))}
      </ul>
    </QuestionForm>
  );
}

/** Quello scelto in git manca, o si apre solo in un terminale. */
export function EditorQuestion({ question, close }: Asked<'editor'>) {
  const { editor: messages } = useMessages().changing.questions;
  const { editors, confirm } = question;
  const [first] = editors;
  const chosenIn = (form: FormData): KnownEditor | undefined =>
    editors.find(({ id }) => id === form.get('editor'))?.id;
  return (
    <QuestionForm
      title={messages.title}
      yes={messages.yes}
      no={messages.no}
      canConfirm={first !== undefined}
      onConfirm={async (form) => {
        const chosen = chosenIn(form);
        return chosen === undefined ? null : confirm(chosen);
      }}
      onClose={close}
    >
      <p>{first === undefined ? messages.nothingFound : messages.explanation}</p>
      <div className="grid gap-2">
        {editors.map(({ id, name }) => (
          <label key={id} className="flex items-center gap-2">
            <input type="radio" name="editor" value={id} defaultChecked={id === first?.id} />
            {name}
          </label>
        ))}
      </div>
      <p className="text-muted">{messages.elsewhere}</p>
      <code className="rounded-sm bg-surface px-2 py-1 text-xs">{EXAMPLE_COMMAND}</code>
    </QuestionForm>
  );
}

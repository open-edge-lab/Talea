import { useMessages } from '../i18n/language';
import { useWorkspaceState } from '../workspace/context';
import { Field, NameField, textOf } from './NameField';
import { toReferenceName } from './names';
import { QuestionForm } from './QuestionForm';
import type { OpenQuestion, Question } from './question';
import { useCommitName } from './use-commit-name';

type Asked<K extends Question['kind']> = {
  readonly question: Extract<Question, { kind: K }>;
  readonly close: OpenQuestion['close'];
};

const nameIn = (form: FormData) => toReferenceName(textOf(form, 'name'));

export function NewBranchQuestion({ question, close }: Asked<'new_branch'>) {
  const { newBranch, name } = useMessages().changing.questions;
  const start = useCommitName(question.start);
  const isPaused = useWorkspaceState(
    ({ status }) => status?.kind === 'ready' && status.value.paused !== null,
  );
  return (
    <QuestionForm
      title={newBranch.title}
      yes={newBranch.yes}
      no={newBranch.no}
      onConfirm={(form) => question.confirm(nameIn(form), form.has('switch'))}
      onClose={close}
    >
      <p className="text-muted">{newBranch.start(start)}</p>
      <NameField label={name} placeholder={newBranch.example} check={question.check} />
      {/* Con un'operazione in pausa non si può lasciare il branch, ma crearne uno sì. */}
      {isPaused === false && (
        <label className="flex items-center gap-2">
          <input type="checkbox" name="switch" defaultChecked />
          {newBranch.switch}
        </label>
      )}
    </QuestionForm>
  );
}

export function RenameBranchQuestion({ question, close }: Asked<'rename_branch'>) {
  const { renameBranch } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={renameBranch.title(question.name)}
      yes={renameBranch.yes}
      no={renameBranch.no}
      onConfirm={(form) => question.confirm(nameIn(form))}
      onClose={close}
    >
      <NameField label={renameBranch.newName} initial={question.name} check={question.check} />
    </QuestionForm>
  );
}

export function DeleteUnmergedQuestion({ question, close }: Asked<'delete_unmerged'>) {
  const { deleteUnmerged, recoverable } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={deleteUnmerged.title(question.name)}
      yes={deleteUnmerged.yes}
      no={deleteUnmerged.no}
      isDangerous
      onClose={close}
    >
      <p>{deleteUnmerged.explanation(question.commits)}</p>
      <p className="text-muted">{recoverable}</p>
    </QuestionForm>
  );
}

export function NewTagQuestion({ question, close }: Asked<'new_tag'>) {
  const { newTag, name } = useMessages().changing.questions;
  const commit = useCommitName(question.commit);
  return (
    <QuestionForm
      title={newTag.title}
      yes={newTag.yes}
      no={newTag.no}
      onConfirm={(form) => question.confirm(nameIn(form), textOf(form, 'message'))}
      onClose={close}
    >
      <p className="text-muted">{newTag.on(commit)}</p>
      <NameField label={name} placeholder={newTag.example} check={question.check} />
      <Field label={newTag.message}>
        <input name="message" autoComplete="off" className="field" />
      </Field>
    </QuestionForm>
  );
}

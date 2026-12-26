import { useMessages } from '../i18n/language';
import { QuestionForm } from './QuestionForm';
import type { OpenQuestion, Question } from './question';

/** Nome ed email mancano di solito al primo commit su un PC nuovo. */
export function IdentityQuestion(props: {
  readonly question: Extract<Question, { kind: 'identity' }>;
  readonly close: OpenQuestion['close'];
}) {
  const { known, confirm } = props.question;
  const { identity: messages } = useMessages().changing.questions;
  const save = (form: FormData) =>
    confirm(
      { name: textOf(form, 'name'), email: textOf(form, 'email') },
      form.has('everywhere') ? 'everywhere' : 'only_here',
    );
  return (
    <QuestionForm
      title={messages.title}
      yes={messages.yes}
      no={messages.no}
      onConfirm={save}
      onClose={props.close}
    >
      <p>{messages.explanation}</p>
      <label className="grid gap-1">
        {messages.name}
        <input
          name="name"
          defaultValue={known.name ?? ''}
          required
          autoComplete="name"
          className="field"
        />
      </label>
      <label className="grid gap-1">
        {messages.email}
        <input
          name="email"
          defaultValue={known.email ?? ''}
          required
          autoComplete="email"
          className="field"
        />
      </label>
      <label className="flex items-center gap-2">
        <input type="checkbox" name="everywhere" defaultChecked />
        {messages.everywhere}
      </label>
    </QuestionForm>
  );
}

function textOf(form: FormData, field: string): string {
  const value = form.get(field);
  return typeof value === 'string' ? value : '';
}

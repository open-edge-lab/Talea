import { useState } from 'react';
import type { AnyBranch } from '../generated/api';
import { useMessages } from '../i18n/language';
import { Field, NameField, textOf } from '../questions/NameField';
import { toReferenceName } from '../questions/names';
import { QuestionForm } from '../questions/QuestionForm';
import type { OpenQuestion, Question } from '../questions/question';
import { addressProblem, editableAddress } from './addresses';

type Asked<K extends Question['kind']> = {
  readonly question: Extract<Question, { kind: K }>;
  readonly close: OpenQuestion['close'];
};

const nameIn = (form: FormData) => toReferenceName(textOf(form, 'name'));
const addressIn = (form: FormData) => textOf(form, 'address').trim();

export function AddRemoteQuestion({ question, close }: Asked<'add_remote'>) {
  const { addRemote, no } = useMessages().remotes.settings;
  return (
    <QuestionForm
      title={addRemote.title}
      yes={addRemote.yes}
      no={no}
      onConfirm={(form) => question.confirm(nameIn(form), addressIn(form))}
      onClose={close}
    >
      <NameField label={addRemote.name} initial={question.proposal} check={question.check} />
      <AddressField />
    </QuestionForm>
  );
}

export function RenameRemoteQuestion({ question, close }: Asked<'rename_remote'>) {
  const { renameRemote, no } = useMessages().remotes.settings;
  return (
    <QuestionForm
      title={renameRemote.title(question.name)}
      yes={renameRemote.yes}
      no={no}
      onConfirm={(form) => question.confirm(nameIn(form))}
      onClose={close}
    >
      <NameField label={renameRemote.name} initial={question.name} check={question.check} />
    </QuestionForm>
  );
}

export function RemoteAddressQuestion({ question, close }: Asked<'remote_address'>) {
  const { address, no } = useMessages().remotes.settings;
  const { name, url, sendsTo } = question.remote;
  const { text, wasHidden } = editableAddress(url);
  const others = sendsTo.filter((place) => place !== url);
  const describe = others.length < sendsTo.length ? address.alsoSends : address.onlyReceives;
  return (
    <QuestionForm
      title={address.title(name)}
      yes={address.yes}
      no={no}
      onConfirm={(form) => question.confirm(addressIn(form))}
      onClose={close}
    >
      <p className="text-muted">
        {others.length === 0 ? address.explanation : describe(others.join(', '))}
      </p>
      <AddressField initial={text} />
      {wasHidden === true && <p className="text-muted">{address.hidden}</p>}
    </QuestionForm>
  );
}

export function RemoveRemoteQuestion({ question, close }: Asked<'remove_remote'>) {
  const messages = useMessages();
  const { removeRemote, no } = messages.remotes.settings;
  return (
    <QuestionForm
      title={removeRemote.title(question.name)}
      yes={removeRemote.yes}
      no={no}
      isDangerous
      onClose={close}
    >
      <p>{removeRemote.explanation}</p>
      <p className="text-muted">{messages.changing.questions.recoverable}</p>
    </QuestionForm>
  );
}

const NOTHING = '';

export function FollowBranchQuestion({ question, close }: Asked<'follow_branch'>) {
  const { follow, no } = useMessages().remotes.settings;
  const { name, current, known } = question;
  // I branch possono essere migliaia: scrivendo, un elenco del sistema porta subito a quello giusto.
  const names = known.map((branch) => `${branch.remote}/${branch.name}`);
  const proposal = current ?? names.find((other) => other.endsWith(`/${name}`)) ?? NOTHING;
  const chosenIn = (form: FormData): AnyBranch | null => {
    const branch = known[names.indexOf(textOf(form, 'branch'))];
    return branch === undefined
      ? null
      : { kind: 'remote', remote: branch.remote, name: branch.name };
  };
  return (
    <QuestionForm
      title={follow.title(name)}
      yes={follow.yes}
      no={no}
      onConfirm={(form) => question.confirm(chosenIn(form))}
      onClose={close}
    >
      <p className="text-muted">{follow.explanation}</p>
      <Field label={follow.branch}>
        <select name="branch" defaultValue={proposal} className="field">
          <option value={NOTHING}>{follow.nothing}</option>
          {names.map((other) => (
            <option key={other}>{other}</option>
          ))}
        </select>
      </Field>
    </QuestionForm>
  );
}

/** Indirizzo di un repository, con il motivo se non va bene. */
function AddressField(props: { readonly initial?: string }) {
  const { initial = '' } = props;
  const { address } = useMessages().remotes.settings;
  const [text, setText] = useState(initial);
  const problem = addressProblem(text);
  const isShown = problem === 'invalid';
  return (
    <Field label={address.label}>
      <input
        name="address"
        value={text}
        onChange={(event) => {
          setText(event.target.value);
          event.target.setCustomValidity('');
        }}
        // Il browser non invia un modulo con un campo che si dichiara non valido.
        ref={(input) => input?.setCustomValidity(problem === null ? '' : address.problems[problem])}
        placeholder={address.example}
        aria-invalid={isShown}
        autoComplete="off"
        spellCheck={false}
        className="field"
      />
      {isShown === true ? (
        <span className="text-removed">{address.problems.invalid}</span>
      ) : (
        <span className="text-muted">{address.hint}</span>
      )}
    </Field>
  );
}

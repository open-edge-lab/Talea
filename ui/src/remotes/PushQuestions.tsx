import { useState } from 'react';
import { Revealed } from '../components/Revealed';
import type { MissingCommits } from '../generated/api';
import { useMessages } from '../i18n/language';
import { Field, NameField, textOf } from '../questions/NameField';
import { toReferenceName } from '../questions/names';
import { QuestionForm } from '../questions/QuestionForm';
import type { OpenQuestion, Question } from '../questions/question';
import { CommitList } from './CommitList';

type Asked<K extends Question['kind']> = {
  readonly question: Extract<Question, { kind: K }>;
  readonly close: OpenQuestion['close'];
};

/** Prima di inviare dove l'utente non si aspetta. Gli indirizzi li ha scritti chi ha preparato il repository. */
export function DestinationQuestion({ question, close }: Asked<'destination'>) {
  const { destination } = useMessages().sending.questions;
  const { name, sendsTo } = question.remote;
  return (
    <QuestionForm
      title={destination.title}
      yes={destination.yes}
      no={destination.no}
      isFinal
      onConfirm={question.confirm}
      onClose={close}
    >
      <p>{destination.explanation(name, sendsTo.length)}</p>
      <ul className="grid gap-1.5">
        {sendsTo.map((address) => (
          <li key={address}>
            <code className="block rounded-[5px] bg-panel px-2.5 py-1.5 break-all">
              <Revealed text={address} />
            </code>
          </li>
        ))}
      </ul>
      <p className="text-muted">{destination.hint}</p>
    </QuestionForm>
  );
}

/** Il primo invio di un branch, o di uno che riceve da un altro con un nome diverso. */
export function PublishQuestion({ question, close }: Asked<'publish'>) {
  const { publish, no } = useMessages().sending.questions;
  const { choice, known, confirm } = question;
  const { branch, followed, remotes } = choice;
  const [remote, setRemote] = useState(choice.remote ?? remotes[0] ?? '');
  const isThere = (name: string) =>
    known.some((other) => other.remote === remote && other.name === name);
  return (
    <QuestionForm
      title={publish.title(branch)}
      yes={publish.yes}
      no={no}
      onConfirm={(form) => confirm({ remote, name: toReferenceName(textOf(form, 'name')) })}
      onClose={close}
    >
      <p className="text-muted">
        {followed === null
          ? publish.first
          : publish.otherName(branch, `${followed.remote}/${followed.name}`)}
      </p>
      {remotes.length > 1 && (
        <Field label={publish.remote}>
          <select
            value={remote}
            onChange={(event) => setRemote(event.target.value)}
            className="field"
          >
            {remotes.map((name) => (
              <option key={name}>{name}</option>
            ))}
          </select>
        </Field>
      )}
      <NameField
        label={remotes.length > 1 ? publish.name : `${publish.name} (${remote})`}
        initial={branch}
        check={() => null}
        hint={(name) => (isThere(name) === true ? publish.exists : null)}
      />
    </QuestionForm>
  );
}

export function PullFirstQuestion({ question, close }: Asked<'pull_first'>) {
  const { pullFirst, no } = useMessages().sending.questions;
  const { commits, total } = question.missing;
  return (
    <QuestionForm title={pullFirst.title(total)} yes={pullFirst.yes} no={no} onClose={close}>
      <CommitList commits={commits} total={total} />
      <p className="text-muted">{pullFirst.hint}</p>
    </QuestionForm>
  );
}

export function OverwriteQuestion({ question, close }: Asked<'overwrite_remote'>) {
  const { overwrite } = useMessages().sending.questions;
  const { difference, merge } = question;
  const { to, missing, isOwnRewrite } = difference;
  return (
    <QuestionForm
      title={overwrite.title(`${to.remote}/${to.name}`)}
      yes={overwrite.yes}
      no={overwrite.no}
      isDangerous
      isFinal
      onClose={close}
    >
      {isOwnRewrite === true && <p>{overwrite.ownRewrite}</p>}
      <Losses
        missing={missing}
        nothing={overwrite.nothingLost}
        explanation={overwrite.lost(missing.total)}
      />
      <p className="text-muted">{overwrite.hint}</p>
      <button
        type="button"
        onClick={() => {
          close(false);
          merge();
        }}
        className="link justify-self-start"
      >
        {overwrite.merge}
      </button>
    </QuestionForm>
  );
}

export function DeleteRemoteBranchQuestion({ question, close }: Asked<'delete_remote_branch'>) {
  const { deleteBranch } = useMessages().sending.questions;
  const { remote, name, onlyThere } = question;
  return (
    <QuestionForm
      title={deleteBranch.title(name, remote)}
      yes={deleteBranch.yes}
      no={deleteBranch.no}
      isDangerous
      isFinal
      onClose={close}
    >
      <p>{deleteBranch.explanation}</p>
      <Losses missing={onlyThere} explanation={deleteBranch.onlyThere(onlyThere.total)} />
    </QuestionForm>
  );
}

export function DeleteRemoteTagQuestion({ question, close }: Asked<'delete_remote_tag'>) {
  const { deleteTag } = useMessages().sending.questions;
  return (
    <QuestionForm
      title={deleteTag.title(question.name)}
      yes={deleteTag.yes}
      no={deleteTag.no}
      isDangerous
      isFinal
      onClose={close}
    >
      <p>{deleteTag.explanation}</p>
    </QuestionForm>
  );
}

/** Commit che spariranno, se ce ne sono. */
function Losses(props: {
  readonly missing: MissingCommits;
  readonly nothing?: string;
  readonly explanation: string;
}) {
  const { missing, nothing, explanation } = props;
  if (missing.total === 0) {
    return nothing !== undefined && <p>{nothing}</p>;
  }
  return (
    <>
      <p>{explanation}</p>
      <CommitList commits={missing.commits} total={missing.total} />
    </>
  );
}

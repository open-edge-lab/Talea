import { useState } from 'react';
import { PersonPicture } from '../accounts/PersonPicture';
import { nameOf } from '../accounts/person';
import { SERVICE_NAMES } from '../accounts/services';
import { FailureNotice } from '../components/FailureNotice';
import { revealed } from '../components/Revealed';
import type { MergeWay } from '../generated/api';
import { useMessages } from '../i18n/language';
import { Field, textOf } from '../questions/NameField';
import { QuestionForm } from '../questions/QuestionForm';
import type { OpenQuestion, Question } from '../questions/question';

interface Asked<K extends Question['kind']> {
  readonly question: Extract<Question, { kind: K }>;
  readonly close: OpenQuestion['close'];
}

export function NewRequestQuestion({ question, close }: Asked<'new_request'>) {
  const { project, branch, target, initial, failure, propose, confirm } = question;
  const { requests: messages } = useMessages();
  const { create, no } = messages.questions;
  const { one } = messages.names[project.service];
  const [into, setInto] = useState(initial.into);
  const [title, setTitle] = useState(initial.title);
  const [body, setBody] = useState(initial.body);
  const [commits, setCommits] = useState(question.commits);
  // Ciò che ha scritto l'utente non si sostituisce con una proposta.
  const [isTouched, setIsTouched] = useState(false);
  const branches = [...new Set([initial.into, ...target.branches])];

  const goInto = async (chosen: string) => {
    setInto(chosen);
    const proposal = await propose(chosen);
    if (proposal === null) {
      return;
    }
    setCommits(proposal.commits);
    if (isTouched === false) {
      setTitle(proposal.title);
      setBody(proposal.body);
    }
  };

  return (
    <QuestionForm
      title={create.title(one)}
      yes={create.yes}
      no={no}
      onConfirm={(form) =>
        confirm({
          into,
          title: title.trim(),
          body,
          isDraft: form.get('draft') !== null,
          reviewers: form.getAll('reviewer').filter((login) => typeof login === 'string'),
        })
      }
      onClose={close}
    >
      <p className="text-muted">
        {`${create.from(branch, commits, project.place.project)} ${create.sendsFirst}`}
      </p>
      <Field label={create.into}>
        <select
          value={into}
          onChange={(event) => void goInto(event.target.value)}
          className="field"
        >
          {branches.map((name) => (
            <option key={name}>{name}</option>
          ))}
        </select>
      </Field>
      <Field label={create.name}>
        <input
          name="title"
          required
          value={title}
          onChange={(event) => {
            setTitle(event.target.value);
            setIsTouched(true);
          }}
          autoComplete="off"
          className="field"
        />
      </Field>
      <Field label={create.body}>
        <textarea
          name="body"
          rows={5}
          value={body}
          onChange={(event) => {
            setBody(event.target.value);
            setIsTouched(true);
          }}
          className="field h-auto py-1.5"
        />
      </Field>
      {target.reviewers.length > 0 && (
        <fieldset className="request-people">
          <legend>{create.reviewers}</legend>
          {target.reviewers.map((person) => (
            <label key={person.login} title={person.login}>
              <input
                type="checkbox"
                name="reviewer"
                value={person.login}
                defaultChecked={initial.reviewers.includes(person.login)}
              />
              <PersonPicture name={nameOf(person)} picture={person.picture} size="small" />
              <span className="truncate">{nameOf(person)}</span>
            </label>
          ))}
        </fieldset>
      )}
      <label className="flex items-center gap-2">
        <input type="checkbox" name="draft" defaultChecked={initial.isDraft} />
        {create.draft}
      </label>
      {failure !== null && <FailureNotice failure={failure} />}
    </QuestionForm>
  );
}

export function ReviewRequestQuestion({ question, close }: Asked<'review_request'>) {
  const { service, verdict, confirm } = question;
  const { requests: messages } = useMessages();
  const { review, no } = messages.questions;
  const isAsking = verdict === 'request_changes';
  return (
    <QuestionForm
      title={isAsking === true ? review.whatToChange : review.comment}
      yes={isAsking === true ? review.askForChanges : review.send}
      no={no}
      onConfirm={(form) => confirm(textOf(form, 'text').trim())}
      onClose={close}
    >
      <Field label={review.text}>
        <textarea
          name="text"
          rows={5}
          required
          // Solo spazi non dicono nulla.
          onInput={(event) => {
            const { currentTarget: field } = event;
            field.setCustomValidity(field.value.trim() === '' ? review.text : '');
          }}
          className="field h-auto py-1.5"
        />
      </Field>
      <p className="text-muted">
        {review.hint(messages.names[service].one, SERVICE_NAMES[service])}
      </p>
    </QuestionForm>
  );
}

export function MergeRequestQuestion({ question, close }: Asked<'merge_request'>) {
  const { project, request, remote, isHere, confirm } = question;
  const { requests: messages } = useMessages();
  const { merge, no } = messages.questions;
  const { mergeWays, deletesBranch } = request;
  // I nomi li ha scelti chi l'ha aperta.
  const branch = revealed(request.summary.branch);
  const into = revealed(request.summary.into);
  const service = SERVICE_NAMES[project.service];
  const [way, setWay] = useState<MergeWay | undefined>(mergeWays[0]);
  // GitHub lo elimina da sé: dopo non ci sarebbe più nulla da eliminare.
  const isDeletedByService = deletesBranch === true && project.service === 'github';
  if (way === undefined) {
    return null;
  }
  return (
    <QuestionForm
      title={merge.title(branch, into)}
      yes={merge.yes}
      no={no}
      isFinal
      onConfirm={(form) => confirm(way, form.get('delete') !== null)}
      onClose={close}
    >
      {mergeWays.length > 1 ? (
        <Field label={merge.how}>
          <select
            value={way}
            onChange={(event) => {
              setWay(mergeWays.find((known) => known === event.target.value));
            }}
            className="field"
          >
            {mergeWays.map((known) => (
              <option key={known} value={known}>
                {merge.ways[known]}
              </option>
            ))}
          </select>
        </Field>
      ) : (
        <p>{merge.ways[way]}</p>
      )}
      {isDeletedByService === true && (
        <p className="text-muted">{merge.isDeletedBy(service, branch)}</p>
      )}
      {isDeletedByService === false && remote !== null && isHere === false && (
        <label className="flex items-center gap-2">
          <input type="checkbox" name="delete" defaultChecked={deletesBranch} />
          {merge.deleteBranch(branch, remote)}
        </label>
      )}
      {isDeletedByService === false && remote !== null && isHere === true && (
        <p className="text-muted">{merge.branchStays}</p>
      )}
      <p className="text-muted">{merge.hint(service)}</p>
    </QuestionForm>
  );
}

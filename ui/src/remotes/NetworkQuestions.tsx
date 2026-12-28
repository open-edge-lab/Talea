import { Revealed } from '../components/Revealed';
import type { QuestionAbout } from '../generated/api';
import { useMessages } from '../i18n/language';
import { QuestionForm } from '../questions/QuestionForm';
import type { OpenQuestion, Question } from '../questions/question';

type NetworkAsked = Extract<Question, { kind: 'network' }>;

interface Asked<Kind extends QuestionAbout['kind']> {
  readonly about: Extract<QuestionAbout, { kind: Kind }>;
  readonly confirm: NetworkAsked['confirm'];
  readonly close: OpenQuestion['close'];
}

/** Ciò che un server, o la propria chiave, chiede per collegarsi. I testi arrivano da fuori: sono solo testo. */
export function NetworkQuestion(props: {
  readonly question: NetworkAsked;
  readonly close: OpenQuestion['close'];
}) {
  const { question, close } = props;
  const { about, confirm } = question;
  switch (about.kind) {
    case 'account':
      return <AccountQuestion about={about} confirm={confirm} close={close} />;
    case 'passphrase':
      return <PassphraseQuestion about={about} confirm={confirm} close={close} />;
    case 'unknown_server':
      return <UnknownServerQuestion about={about} confirm={confirm} close={close} />;
    case 'other':
      return <OtherQuestion about={about} confirm={confirm} close={close} />;
  }
}

/** Una password si passa così com'è: può cominciare o finire con uno spazio. */
function written(form: FormData, name: string): string {
  const text = form.get(name);
  return typeof text === 'string' ? text : '';
}

function AccountQuestion({ about, confirm, close }: Asked<'account'>) {
  const { account } = useMessages().remotes.questions;
  const { server, user, canBeKept, isExposed } = about;
  return (
    <QuestionForm
      title={account.title(server)}
      yes={account.yes}
      no={account.no}
      onConfirm={(form) =>
        confirm({
          kind: 'account',
          user: user ?? written(form, 'user').trim(),
          password: written(form, 'password'),
          isKept: form.has('keep'),
        })
      }
      onClose={close}
    >
      {user === null ? (
        <label className="grid gap-1">
          {account.user}
          <input
            name="user"
            required
            autoComplete="username"
            spellCheck={false}
            className="field"
          />
        </label>
      ) : (
        <p>{account.as(user)}</p>
      )}
      <label className="grid gap-1">
        {account.password}
        <input
          name="password"
          type="password"
          required
          autoComplete="current-password"
          className="field"
        />
      </label>
      <label className="flex items-center gap-2">
        <input type="checkbox" name="keep" defaultChecked />
        {canBeKept === true ? account.keep : account.keepUntilClosed}
      </label>
      {isExposed === true && <p className="text-removed">{account.exposed}</p>}
      <p className="text-muted">{account.hint}</p>
    </QuestionForm>
  );
}

function PassphraseQuestion({ about, confirm, close }: Asked<'passphrase'>) {
  const { passphrase } = useMessages().remotes.questions;
  return (
    <QuestionForm
      title={passphrase.title}
      yes={passphrase.yes}
      no={passphrase.no}
      onConfirm={(form) => confirm({ kind: 'text', text: written(form, 'text') })}
      onClose={close}
    >
      <p className="wrap-anywhere">
        <Revealed text={passphrase.explanation(about.key)} />
      </p>
      <label className="grid gap-1">
        {passphrase.label}
        <input name="text" type="password" required autoComplete="off" className="field" />
      </label>
      <p className="text-muted">{passphrase.hint}</p>
    </QuestionForm>
  );
}

function UnknownServerQuestion({ about, confirm, close }: Asked<'unknown_server'>) {
  const { unknownServer } = useMessages().remotes.questions;
  return (
    <QuestionForm
      title={unknownServer.title(about.server)}
      yes={unknownServer.yes}
      no={unknownServer.no}
      isFinal
      onConfirm={() => confirm({ kind: 'confirmed' })}
      onClose={close}
    >
      <p>{unknownServer.explanation}</p>
      <code className="select-all rounded-[5px] bg-panel px-2.5 py-1.5 wrap-anywhere">
        <Revealed text={about.fingerprint} />
      </code>
      <p className="text-muted">{unknownServer.hint}</p>
    </QuestionForm>
  );
}

function OtherQuestion({ about, confirm, close }: Asked<'other'>) {
  const { other } = useMessages().remotes.questions;
  return (
    <QuestionForm
      title={other.title}
      yes={other.yes}
      no={other.no}
      onConfirm={(form) => confirm({ kind: 'text', text: written(form, 'text') })}
      onClose={close}
    >
      <code className="rounded-[5px] bg-panel px-2.5 py-1.5 whitespace-pre-wrap wrap-anywhere">
        <Revealed text={about.text} />
      </code>
      <label className="grid gap-1">
        {other.label}
        <input name="text" type="password" required autoComplete="off" className="field" />
      </label>
      <p className="text-muted">{other.hint}</p>
    </QuestionForm>
  );
}

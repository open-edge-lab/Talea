import { ProgramList } from '../components/ProgramList';
import { useMessages } from '../i18n/language';
import { QuestionForm } from './QuestionForm';
import type { OpenQuestion, Question } from './question';

/** Prima di modificare un repository si mostra ciò che può avviare. */
export function TrustQuestion(props: {
  readonly question: Extract<Question, { kind: 'trust' }>;
  readonly close: OpenQuestion['close'];
}) {
  const { programs, areChanged, confirm } = props.question;
  const { trust } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={trust.title}
      yes={trust.yes}
      no={trust.no}
      onConfirm={confirm}
      onClose={props.close}
    >
      {areChanged === true && <p className="notice">{trust.areChanged}</p>}
      <ProgramList programs={programs} />
      <p className="text-muted">{trust.hint}</p>
    </QuestionForm>
  );
}

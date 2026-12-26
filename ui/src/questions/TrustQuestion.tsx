import { chosenPrograms, ProgramList } from '../components/ProgramList';
import { useMessages } from '../i18n/language';
import { QuestionForm } from './QuestionForm';
import type { OpenQuestion, Question } from './question';

/** Prima di modificare un repository si mostrano i programmi che porta con sé. */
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
      <p>{trust.explanation}</p>
      <ProgramList programs={chosenPrograms(programs)} />
      <p className="text-muted">{trust.hint}</p>
    </QuestionForm>
  );
}

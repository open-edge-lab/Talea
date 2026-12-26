import { useMessages } from '../i18n/language';
import { useChangesState } from '../workspace/context';
import { DiscardAllQuestion, DiscardLinesQuestion, DiscardQuestion } from './DiscardQuestion';
import { IdentityQuestion } from './IdentityQuestion';
import { QuestionForm } from './QuestionForm';
import type { OpenQuestion, Question } from './question';
import { TrustQuestion } from './TrustQuestion';

/** Domanda in attesa di risposta, se c'è. */
export function CurrentQuestion() {
  const open = useChangesState((state) => state.question);
  // Ogni domanda riparte da zero, anche se è dello stesso tipo di quella appena chiusa.
  return open !== null && <Asked key={open.id} open={open} />;
}

function Asked(props: { readonly open: OpenQuestion }) {
  const { question, close } = props.open;
  switch (question.kind) {
    case 'discard':
      return <DiscardQuestion question={question} close={close} />;
    case 'discard_lines':
      return <DiscardLinesQuestion question={question} close={close} />;
    case 'discard_all':
      return <DiscardAllQuestion question={question} close={close} />;
    case 'trust':
      return <TrustQuestion question={question} close={close} />;
    case 'identity':
      return <IdentityQuestion question={question} close={close} />;
    case 'amend_pushed':
      return <AmendPushedQuestion question={question} close={close} />;
  }
}

function AmendPushedQuestion(props: {
  readonly question: Extract<Question, { kind: 'amend_pushed' }>;
  readonly close: OpenQuestion['close'];
}) {
  const { upstream, confirm } = props.question;
  const { amendPushed } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={amendPushed.title}
      yes={amendPushed.yes}
      no={amendPushed.no}
      isDangerous
      onConfirm={confirm}
      onClose={props.close}
    >
      <p>{amendPushed.explanation(upstream)}</p>
    </QuestionForm>
  );
}

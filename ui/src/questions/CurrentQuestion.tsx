import { useMessages } from '../i18n/language';
import { NetworkQuestion } from '../remotes/NetworkQuestions';
import {
  DeleteRemoteBranchQuestion,
  DeleteRemoteTagQuestion,
  DestinationQuestion,
  OverwriteQuestion,
  PublishQuestion,
  PullFirstQuestion,
} from '../remotes/PushQuestions';
import {
  AddRemoteQuestion,
  FollowBranchQuestion,
  RemoteAddressQuestion,
  RemoveRemoteQuestion,
  RenameRemoteQuestion,
} from '../remotes/RemoteSettingsQuestions';
import { RewrittenQuestion } from '../remotes/RewrittenQuestion';
import {
  MergeRequestQuestion,
  NewRequestQuestion,
  ReviewRequestQuestion,
} from '../requests/RequestQuestions';
import { useChangesState } from '../workspace/context';
import {
  DeleteUnmergedQuestion,
  NewBranchQuestion,
  NewTagQuestion,
  RenameBranchQuestion,
} from './BranchQuestions';
import { DiscardAllQuestion, DiscardLinesQuestion, DiscardQuestion } from './DiscardQuestion';
import { NewFolderQuestion, RemoveFolderQuestion } from './FolderQuestions';
import {
  AbandonPausedQuestion,
  EditorQuestion,
  LeaveDraftsQuestion,
  ResetHardQuestion,
  RewritePublishedQuestion,
  SkipPausedQuestion,
} from './HistoryQuestions';
import { IdentityQuestion } from './IdentityQuestion';
import { QuestionForm } from './QuestionForm';
import type { OpenQuestion, Question } from './question';
import { DropStashQuestion, InTheWayQuestion } from './StashQuestions';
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
    case 'in_the_way':
      return <InTheWayQuestion question={question} close={close} />;
    case 'new_branch':
      return <NewBranchQuestion question={question} close={close} />;
    case 'rename_branch':
      return <RenameBranchQuestion question={question} close={close} />;
    case 'delete_unmerged':
      return <DeleteUnmergedQuestion question={question} close={close} />;
    case 'new_tag':
      return <NewTagQuestion question={question} close={close} />;
    case 'drop_stash':
      return <DropStashQuestion question={question} close={close} />;
    case 'new_folder':
      return <NewFolderQuestion question={question} close={close} />;
    case 'remove_folder':
      return <RemoveFolderQuestion question={question} close={close} />;
    case 'rewrite_published':
      return <RewritePublishedQuestion question={question} close={close} />;
    case 'reset_hard':
      return <ResetHardQuestion question={question} close={close} />;
    case 'abandon_paused':
      return <AbandonPausedQuestion question={question} close={close} />;
    case 'skip_paused':
      return <SkipPausedQuestion question={question} close={close} />;
    case 'leave_drafts':
      return <LeaveDraftsQuestion question={question} close={close} />;
    case 'editor':
      return <EditorQuestion question={question} close={close} />;
    case 'add_remote':
      return <AddRemoteQuestion question={question} close={close} />;
    case 'rename_remote':
      return <RenameRemoteQuestion question={question} close={close} />;
    case 'remote_address':
      return <RemoteAddressQuestion question={question} close={close} />;
    case 'remove_remote':
      return <RemoveRemoteQuestion question={question} close={close} />;
    case 'follow_branch':
      return <FollowBranchQuestion question={question} close={close} />;
    case 'remote_rewritten':
      return <RewrittenQuestion question={question} close={close} />;
    case 'destination':
      return <DestinationQuestion question={question} close={close} />;
    case 'publish':
      return <PublishQuestion question={question} close={close} />;
    case 'pull_first':
      return <PullFirstQuestion question={question} close={close} />;
    case 'overwrite_remote':
      return <OverwriteQuestion question={question} close={close} />;
    case 'delete_remote_branch':
      return <DeleteRemoteBranchQuestion question={question} close={close} />;
    case 'delete_remote_tag':
      return <DeleteRemoteTagQuestion question={question} close={close} />;
    case 'new_request':
      return <NewRequestQuestion question={question} close={close} />;
    case 'review_request':
      return <ReviewRequestQuestion question={question} close={close} />;
    case 'merge_request':
      return <MergeRequestQuestion question={question} close={close} />;
    case 'network':
      return <NetworkQuestion question={question} close={close} />;
  }
}

function AmendPushedQuestion(props: {
  readonly question: Extract<Question, { kind: 'amend_pushed' }>;
  readonly close: OpenQuestion['close'];
}) {
  const { upstream } = props.question;
  const { amendPushed } = useMessages().changing.questions;
  return (
    <QuestionForm
      title={amendPushed.title}
      yes={amendPushed.yes}
      no={amendPushed.no}
      isDangerous
      onClose={props.close}
    >
      <p>{amendPushed.explanation(upstream)}</p>
    </QuestionForm>
  );
}

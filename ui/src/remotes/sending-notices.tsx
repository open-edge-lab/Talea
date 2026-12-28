import type { SendingNotice } from '../changes/changes-state';
import { Refusal } from '../components/Refusal';
import { useMessages } from '../i18n/language';
import type { SendingMessages } from '../i18n/sending/messages';

/** Racconta com'è andato un invio. */
export function describeSending(
  notice: Exclude<SendingNotice, { kind: 'push_refused' }>,
  { notices }: SendingMessages,
): string {
  switch (notice.kind) {
    case 'pushed': {
      const { to, commits, tags } = notice.outcome;
      const pushed = notices.pushed(commits, `${to.remote}/${to.name}`);
      return tags === 0 ? pushed : `${pushed}. ${notices.tags(tags)}`;
    }
    case 'nothing_to_push':
      return notices.upToDate;
    case 'tag_pushed': {
      const { name, remote, outcome } = notice;
      const texts = {
        done: notices.tagPushed,
        up_to_date: notices.tagUpToDate,
        taken: notices.tagTaken,
      };
      return texts[outcome](name, remote);
    }
    case 'deleted_from_remote': {
      const texts = {
        done: notices.deleted,
        already_gone: notices.alreadyGone,
        changed: notices.changed,
      };
      return texts[notice.outcome](notice.name);
    }
  }
}

/** Un hook ha fermato l'invio, o il server non lo ha accettato. */
export function PushRefusal(props: {
  readonly notice: Extract<SendingNotice, { kind: 'push_refused' }>;
}) {
  const { refusedByHook, refusedByServer, refusedInSilence } = useMessages().sending.notices;
  const { by, output } = props.notice;
  const byHook = output === '' ? refusedInSilence : refusedByHook;
  return <Refusal summary={by === 'server' ? refusedByServer : byHook} output={output} />;
}

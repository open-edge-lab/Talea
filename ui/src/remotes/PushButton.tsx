import { useMessages } from '../i18n/language';
import type { MenuEntries } from '../menus/menu-subject';
import { useChanges, useWorkspaceState } from '../workspace/context';
import { NetworkPair } from './NetworkPair';
import { useHeadUpstream, useIsPaused } from './use-head';

/** Invia agli altri i commit del branch corrente. */
export function PushButton() {
  const { sending } = useMessages();
  const changes = useChanges();
  const upstream = useHeadUpstream();
  const ahead = useWorkspaceState(({ references, distances }) => {
    const head = references.kind === 'ready' ? references.value.head : null;
    return head?.kind === 'branch' ? (distances.get(head.name)?.ahead ?? 0) : 0;
  });
  const sendingTo = useWorkspaceState((state) => state.sendingTo);
  const isPaused = useIsPaused();
  const { hints } = sending;
  const toUpstream = ahead === 0 ? hints.nothing : hints.ahead(ahead, upstream ?? '');
  const hint = sendingTo === null ? toUpstream : hints.elsewhere(sendingTo);
  const entries: MenuEntries = [
    { label: sending.push, detail: 'push', run: () => void changes.push() },
    { label: sending.withTags, detail: 'push --follow-tags', run: () => void changes.push(true) },
    null,
    {
      label: sending.overwrite,
      detail: 'push --force-with-lease',
      isDangerous: true,
      run: () => void changes.overwriteRemote(),
    },
  ];
  return (
    <NetworkPair
      button="send"
      icon="send"
      label={sending.button}
      hint={upstream === null ? hints.publish : hint}
      count={ahead}
      isDisabled={isPaused}
      describe={({ phase }) => sending.progress[phase]}
      onRun={() => void changes.push()}
      more={sending.more}
      entries={entries}
    />
  );
}

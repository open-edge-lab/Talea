import { useMessages } from '../i18n/language';
import type { MenuEntries } from '../menus/menu-subject';
import { useChanges, useWorkspaceState } from '../workspace/context';
import { NetworkPair } from './NetworkPair';

/** Riceve ciò che hanno inviato gli altri, e lo unisce al branch corrente. */
export function PullButton(props: {
  /** Vero se Talea controlla il remoto da sola, ogni tanto. */
  readonly isAutomatic: boolean;
  readonly onAutomatic: (isAutomatic: boolean) => void;
}) {
  const { isAutomatic, onAutomatic } = props;
  const { receive, receiving } = useMessages().remotes;
  const changes = useChanges();
  const behind = useWorkspaceState(({ references, distances }) => {
    const head = references.kind === 'ready' ? references.value.head : null;
    return head?.kind === 'branch' ? (distances.get(head.name)?.behind ?? 0) : 0;
  });
  // Con un'operazione in pausa non si può unire altro. Scaricare sì.
  const isPaused = useWorkspaceState(
    ({ status }) =>
      status?.kind === 'ready' &&
      (status.value.paused !== null || status.value.conflicted.length > 0),
  );
  const joining: MenuEntries = [
    { label: receive.merge, detail: 'pull', run: () => void changes.pull('pull.merge') },
    { label: receive.rebase, detail: 'pull --rebase', run: () => void changes.pull('pull.rebase') },
  ];
  const entries: MenuEntries = [
    ...(isPaused === true ? [] : joining),
    { label: receive.fetch, detail: 'fetch', run: () => void changes.fetch() },
    null,
    {
      label: isAutomatic === true ? receive.stopAutomatic : receive.startAutomatic,
      detail: 'fetch',
      run: () => {
        onAutomatic(!isAutomatic);
        changes.explainAutomaticFetch(!isAutomatic);
      },
    },
  ];
  return (
    <NetworkPair
      button="receive"
      icon="receive"
      label={receive.button}
      hint={behind === 0 ? receive.hint : receive.behind(behind)}
      count={behind}
      isDisabled={isPaused}
      describe={({ phase }) => receiving[phase]}
      onRun={() => void changes.pull()}
      more={receive.more}
      entries={entries}
    />
  );
}

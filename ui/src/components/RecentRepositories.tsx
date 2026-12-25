import { useCallback, useState } from 'react';
import { useMessages } from '../i18n/language';
import { useLoaded } from '../state/use-loaded';
import type { Transport } from '../transport/transport';
import { Icon } from './Icon';

/** Repository aperti di recente: un clic li riapre. Non compare se non ce ne sono. */
export function RecentRepositories(props: {
  readonly transport: Transport;
  /** Percorso di quello già aperto, da non riproporre. */
  readonly current: string | null;
  readonly onOpen: (path: string) => void;
}) {
  const { transport, current, onOpen } = props;
  const { recent: messages } = useMessages();
  const [forgotten, setForgotten] = useState(0);
  const load = useCallback(() => transport.call('repo.recent', {}), [transport]);
  const recent = useLoaded(load, { subject: transport, version: forgotten });
  const others = recent.kind === 'ready' ? recent.value.filter(({ path }) => path !== current) : [];
  if (others.length === 0) {
    return null;
  }
  const forget = async (path: string) => {
    await transport.call('repo.forget', { path });
    setForgotten((count) => count + 1);
  };
  return (
    <section>
      <h2 className="mb-1 font-semibold">{messages.title}</h2>
      <ul className="-mx-2 max-h-72 overflow-y-auto">
        {others.map(({ path, name }) => (
          <li key={path} className="group flex items-center rounded-[5px] hover:bg-selected">
            <button
              type="button"
              title={path}
              onClick={() => onOpen(path)}
              className="flex h-9 min-w-0 flex-1 items-baseline gap-3 px-2 leading-9"
            >
              <span className="shrink-0 font-[560]">{name}</span>
              <span className="truncate text-muted">{path}</span>
            </button>
            <button
              type="button"
              title={messages.forget}
              aria-label={`${messages.forget}: ${name}`}
              onClick={() => void forget(path)}
              className="mr-1 grid size-7 place-items-center rounded-sm opacity-0 group-hover:opacity-100 hover:bg-surface focus-visible:opacity-100"
            >
              <Icon name="close" isSmall />
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

import { useEffect, useState } from 'react';
import type { AppInfo } from '../generated/api';
import { useMessages } from '../i18n/language';
import type { Failure, Transport } from '../transport/transport';
import { FailureNotice } from './FailureNotice';

type InfoState =
  | { readonly kind: 'loading' }
  | { readonly kind: 'ready'; readonly info: AppInfo }
  | { readonly kind: 'failed'; readonly failure: Failure };

/** Nome, versioni e avvisi che riguardano il git installato. */
export function AppHeader(props: { readonly transport: Transport }) {
  const { transport } = props;
  const messages = useMessages();
  const [state, setState] = useState<InfoState>({ kind: 'loading' });

  useEffect(() => {
    let isCurrent = true;
    const load = async () => {
      const result = await transport.call('app.info', {});
      if (isCurrent === true) {
        setState(
          result.ok === true
            ? { kind: 'ready', info: result.value }
            : { kind: 'failed', failure: result.failure },
        );
      }
    };
    void load();
    return () => {
      isCurrent = false;
    };
  }, [transport]);

  return (
    <header className="flex flex-col gap-3">
      <div className="flex items-center gap-3">
        <img src="/talea.svg" alt="" className="size-9" />
        <div>
          <h1 className="text-lg leading-tight font-semibold">Talea</h1>
          <p className="text-sm text-muted">{messages.tagline}</p>
        </div>
        {state.kind === 'ready' && (
          <p className="ml-auto text-right text-xs text-muted">
            {state.info.version}
            {state.info.git.kind === 'available' && (
              <>
                <br />
                {messages.git.version(state.info.git.version)}
              </>
            )}
          </p>
        )}
      </div>
      {state.kind === 'failed' && <FailureNotice failure={state.failure} />}
      {state.kind === 'ready' && <GitNotice info={state.info} />}
    </header>
  );
}

function GitNotice(props: { readonly info: AppInfo }) {
  const messages = useMessages();
  const { git } = props.info;
  if (git.kind === 'unavailable') {
    return (
      <p role="alert" className="rounded-md border border-danger/40 bg-danger/10 p-3 text-sm">
        {messages.errors[git.code]}
      </p>
    );
  }
  if (git.hasUnsafeClone === true) {
    return (
      <p className="rounded-md border border-warning/40 bg-warning/10 p-3 text-sm">
        {messages.git.unsafeClone(git.version)}
      </p>
    );
  }
  return null;
}

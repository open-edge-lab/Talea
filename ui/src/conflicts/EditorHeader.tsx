import type { ReactNode } from 'react';
import { Icon } from '../components/Icon';
import { ShortenedName } from '../components/ShortenedName';
import { useMessages } from '../i18n/language';
import { useActions } from '../workspace/context';

/** Nome del file, comandi e ritorno al grafo. */
export function EditorHeader(props: { readonly path: string; readonly children?: ReactNode }) {
  const { path, children } = props;
  const { difference } = useMessages();
  const actions = useActions();
  return (
    <header className="compose-header">
      <h1 className="mr-auto min-w-0 font-[650]" title={path}>
        <ShortenedName name={path} />
      </h1>
      {children}
      <button type="button" className="tool" onClick={actions.closeFile}>
        <Icon name="close" />
        <span>{difference.back}</span>
      </button>
    </header>
  );
}

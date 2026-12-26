import { type ReactNode, useContext } from 'react';
import { useMessages } from '../i18n/language';
import type { LineKey } from './choice';
import { ChoosingContext } from './choosing';

/** Righe cambiate che si toccano, con i comandi per spostarle o scartarle tutte insieme. */
export function ChangedRows(props: {
  readonly lines: readonly LineKey[];
  readonly children: ReactNode;
}) {
  const { lines, children } = props;
  const choosing = useContext(ChoosingContext);
  const { files, lines: messages } = useMessages().changing;
  if (choosing === null) {
    return children;
  }
  const { move, discard } = choosing;
  return (
    <div className="code-block">
      <div className="code-block-commands">
        {discard !== null && (
          <button type="button" onClick={() => discard(lines)} className="button">
            {messages.discard}
          </button>
        )}
        <button type="button" onClick={() => move(lines)} className="button button-primary">
          {discard === null ? files.unstage : files.stage}
        </button>
      </div>
      {children}
    </div>
  );
}

import { useState } from 'react';
import { useMessages } from '../i18n/language';
import type { Transport } from '../transport/transport';
import type { RepositoryOpener } from '../workspace/RepositoryMenu';
import { CloneDialog } from './CloneDialog';

/** Clona il repository di un altro computer, e lo apre. */
export function CloneButton(props: {
  readonly transport: Transport;
  readonly opener: RepositoryOpener;
}) {
  const { transport, opener } = props;
  const { cloning } = useMessages();
  const [isOpen, setIsOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        onClick={() => setIsOpen(true)}
        className="button self-start justify-self-start"
      >
        {cloning.button}
      </button>
      {isOpen === true && (
        <CloneDialog transport={transport} opener={opener} onClose={() => setIsOpen(false)} />
      )}
    </>
  );
}

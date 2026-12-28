import { useEffect, useId, useRef, useState } from 'react';
import type { Cloned } from '../generated/api';
import { useMessages } from '../i18n/language';
import { NetworkQuestion } from '../remotes/NetworkQuestions';
import type { Failure, Transport } from '../transport/transport';
import type { RepositoryOpener } from '../workspace/RepositoryMenu';
import { CloneForm } from './CloneForm';
import { CloneProgress } from './CloneProgress';
import { MissingFiles } from './MissingFiles';
import { useClone } from './use-clone';

type Outcome =
  | { readonly kind: 'none' }
  | { readonly kind: 'interrupted' }
  | { readonly kind: 'failed'; readonly failure: Failure }
  | { readonly kind: 'cloned'; readonly cloned: Cloned };

/** Tutto il clone, dall'indirizzo all'apertura. Finché scarica non si può chiudere: si interrompe. */
export function CloneDialog(props: {
  readonly transport: Transport;
  readonly opener: RepositoryOpener;
  readonly onClose: () => void;
}) {
  const { transport, opener, onClose } = props;
  const { cloning } = useMessages();
  const titleId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const [outcome, setOutcome] = useState<Outcome>({ kind: 'none' });
  const clone = useClone(transport);
  const { activity } = clone;

  useEffect(() => dialog.current?.showModal(), []);

  const open = async ({ repository }: Cloned) => {
    const { layout } = repository;
    const isOpen = await opener.open(layout.kind === 'bare' ? layout.gitDir : layout.workTree);
    if (isOpen === true) {
      onClose();
    }
  };

  const start = async (address: string, folder: string) => {
    setOutcome({ kind: 'none' });
    const result = await clone.start(address, folder);
    if (result.ok === true) {
      setOutcome({ kind: 'cloned', cloned: result.value });
      if (result.value.files.kind === 'written') {
        await open(result.value);
      }
      return;
    }
    const { failure } = result;
    const wasInterrupted = failure.kind === 'engine' && failure.error.code === 'change_interrupted';
    setOutcome(wasInterrupted === true ? { kind: 'interrupted' } : { kind: 'failed', failure });
  };

  const leave = () => {
    if (activity === null) {
      onClose();
    } else {
      clone.interrupt();
    }
  };

  const question = activity === null || activity === 'starting' ? null : activity.question;
  return (
    <dialog
      ref={dialog}
      aria-labelledby={titleId}
      onCancel={(event) => {
        // Vale solo per questo dialogo, e non per le domande che gli stanno sopra.
        if (event.target === dialog.current) {
          event.preventDefault();
          leave();
        }
      }}
      // I tasti della schermata sotto non valgono finché il dialogo è aperto.
      onKeyDown={(event) => event.stopPropagation()}
      className="question"
    >
      {outcome.kind === 'cloned' ? (
        <MissingFiles
          titleId={titleId}
          cloned={outcome.cloned}
          opening={opener.opening}
          onOpen={() => void open(outcome.cloned)}
        />
      ) : (
        <CloneForm
          titleId={titleId}
          transport={transport}
          shell={opener.shell}
          isRunning={activity !== null}
          failure={outcome.kind === 'failed' ? outcome.failure : null}
          onStart={(address, folder) => void start(address, folder)}
          onLeave={leave}
        >
          {activity !== null && (
            <CloneProgress transfer={activity === 'starting' ? null : activity.transfer} />
          )}
          {outcome.kind === 'interrupted' && (
            <p role="status" className="text-muted">
              {cloning.interrupted}
            </p>
          )}
        </CloneForm>
      )}
      {question !== null && (
        <NetworkQuestion
          key={question.id}
          question={{
            kind: 'network',
            about: question.about,
            confirm: async (answer) => {
              await clone.answer(question.id, answer);
              return null;
            },
          }}
          close={(isAnswered) => {
            if (isAnswered === false) {
              void clone.answer(question.id, { kind: 'refused' });
            }
          }}
        />
      )}
    </dialog>
  );
}

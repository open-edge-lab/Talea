import { type RefObject, useMemo, useState } from 'react';
import { Icon } from '../components/Icon';
import type { WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useConflictWords } from '../paused/use-sides';
import { useChanges, useWorkspace } from '../workspace/context';
import { ComposerFooter } from './ComposerFooter';
import { changeEnd } from './caret';
import {
  compose,
  type Draft,
  differenceBetween,
  EMPTY_DRAFT,
  resultOf,
  takeEverywhere,
  undecidedIn,
  writtenIn,
} from './draft';
import { useDraft } from './drafts';
import { EditorHeader } from './EditorHeader';
import { EditorNotices } from './EditorNotices';
import { unwritableIn } from './encoding';
import { haveOneEnding, isMixed, withOneEnding } from './endings';
import { editableText } from './lines';
import { Panes } from './Panes';
import { SideHead } from './SideHead';
import type { KnownConflict, TextConflict } from './use-conflict';
import { useEditorKeys } from './use-editor-keys';
import { type Places, usePlaces } from './use-places';
import { SIDES } from './Versions';

/** Le due versioni di un testo affiancate, e sotto il risultato, in cui si può scrivere. */
export function Composer(props: {
  readonly path: string;
  readonly content: TextConflict;
  readonly conflict: KnownConflict;
  readonly status: WorkTreeStatus;
  /** Vero se il file non è più in conflitto: si può solo guardare e copiare. */
  readonly isGone: boolean;
  readonly panel: RefObject<HTMLElement | null>;
  readonly onResolved: () => void;
}) {
  const { path, content, conflict, status, isGone, panel, onResolved } = props;
  const { parts, lineEnding, encoding, version, source, mark } = content;
  const { conflictEditor: messages } = useMessages();
  const words = useConflictWords(status);
  const changes = useChanges();
  const { store } = useWorkspace();
  const [isSaving, setIsSaving] = useState(false);
  // Dopo aver salvato, finché il file non è stato riletto non si sa a che punto è.
  const [awaited, setAwaited] = useState(0);
  const isBusy = isSaving === true || conflict.readAt < awaited;
  const [draft, drafting] = useDraft(path, source);
  const undecided = undecidedIn(parts, draft);
  const places = usePlaces(parts, { first: undecided[0], panel, isAnother: conflict.isAnother });
  const { clashes, current, show, expand } = places;
  // Se una versione ha cambiato come vanno a capo tutte le righe, prendendo qualcosa da entrambe si mescolano.
  const isUniform = useMemo(() => haveOneEnding(parts), [parts]);
  const isMixing = useMemo(
    () => isUniform === true && isMixed(parts, draft) === true,
    [isUniform, parts, draft],
  );
  const unwritable = useMemo(() => unwritableIn(writtenIn(draft), encoding), [draft, encoding]);
  const isReady = undecided.length === 0 && unwritable.length === 0;
  const canSave = isReady === true && isBusy === false && isGone === false;

  const save = async () => {
    if (canSave === false) {
      return;
    }
    setIsSaving(true);
    const text = compose(parts, draft, lineEnding);
    const isResolved = await changes.composeConflict({
      path,
      text: text === '' ? '' : mark + text,
      version,
    });
    setIsSaving(false);
    setAwaited(store.state.getState().refreshes);
    if (isResolved === false) {
      return;
    }
    drafting.settle(draft);
    // Chi intanto ha scritto altro resta qui: passando oltre non si accorgerebbe che manca.
    if (drafting.read() === draft) {
      onResolved();
    }
  };

  /** Dopo un passo indietro o avanti si vede che cosa è cambiato, e chi stava scrivendo riparte da lì. */
  const follow = (next: Draft | null) => {
    const index = next === null ? null : differenceBetween(draft, next);
    const part = index === null ? undefined : parts[index];
    if (next === null || index === null || part === undefined) {
      return;
    }
    show(index);
    if (places.result.current?.contains(document.activeElement) === true) {
      const textIn = (one: Draft) => editableText(resultOf(part, one.get(index)));
      // Aperto anche se non ci resta nulla di scritto: chiudendosi porterebbe via il cursore.
      expand(index, changeEnd(textIn(draft), textIn(next)));
    }
  };

  useEditorKeys(panel, {
    go: (step) => places.go(step, true),
    save: () => void save(),
    undo: () => follow(drafting.undo()),
    redo: () => follow(drafting.redo()),
  });

  return (
    <>
      <EditorHeader path={path}>
        {current !== null && (
          <>
            <Step places={places} step={-1} />
            <p className="px-1 text-muted">
              {messages.position(clashes.indexOf(current) + 1, clashes.length)}
            </p>
            <Step places={places} step={1} />
          </>
        )}
        <button
          type="button"
          className="tool ml-2"
          title={messages.restartHint}
          disabled={draft.size === 0}
          onClick={() => drafting.change(() => EMPTY_DRAFT)}
        >
          <Icon name="undo" />
          <span>{messages.restart}</span>
        </button>
      </EditorHeader>
      <EditorNotices
        path={path}
        status={status}
        conflict={conflict}
        isGone={isGone}
        isWrittenByHand={content.isWrittenByHand}
        onRead={() => compose(parts, draft, lineEnding)}
      />
      <div className="compose-heads">
        {SIDES.map((side) => (
          <SideHead
            key={side}
            side={side}
            name={words.sides[side]}
            role={messages.roles[status.paused?.kind ?? 'stash'][side]}
            onTakeAll={
              clashes.length === 0
                ? null
                : () => drafting.change((known) => takeEverywhere(parts, known, side))
            }
          />
        ))}
      </div>
      <Panes
        content={content}
        path={path}
        names={words.sides}
        draft={draft}
        drafting={drafting}
        places={places}
      />
      <ComposerFooter
        undecided={undecided.length}
        unwritable={unwritable}
        isSaving={isBusy}
        onUnify={
          isMixing === true
            ? (ending) => drafting.change((known) => withOneEnding(parts, known, ending))
            : null
        }
        onSave={canSave === true ? () => void save() : null}
      />
    </>
  );
}

function Step(props: { readonly places: Places; readonly step: 1 | -1 }) {
  const { places, step } = props;
  const { conflictEditor: messages } = useMessages();
  return (
    <button
      type="button"
      className="tool"
      aria-label={step === 1 ? messages.next : messages.previous}
      title={step === 1 ? messages.nextHint : messages.previousHint}
      onClick={() => places.go(step, false)}
    >
      <Icon name={step === 1 ? 'down' : 'up'} />
    </button>
  );
}

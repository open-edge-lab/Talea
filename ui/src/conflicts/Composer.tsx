import { type RefObject, useMemo, useState } from 'react';
import { Icon } from '../components/Icon';
import type { ConflictContent, WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useConflictWords } from '../paused/use-sides';
import { useChanges } from '../workspace/context';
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
import { unwritableIn } from './encoding';
import { editableText } from './lines';
import { Panes } from './Panes';
import { SideHead } from './SideHead';
import { useEditorKeys } from './use-editor-keys';
import { type Places, usePlaces } from './use-places';
import { SIDES } from './Versions';
import { WrittenNotice } from './WrittenNotice';

/** Le due versioni di un testo affiancate, e sotto il risultato, in cui si può scrivere. */
export function Composer(props: {
  readonly path: string;
  readonly content: Extract<ConflictContent, { kind: 'text' }>;
  readonly status: WorkTreeStatus;
  readonly panel: RefObject<HTMLElement | null>;
  readonly onResolved: () => void;
}) {
  const { path, content, status, panel, onResolved } = props;
  const { parts, lineEnding, encoding, version } = content;
  const { conflictEditor: messages } = useMessages();
  const words = useConflictWords(status);
  const changes = useChanges();
  const [isSaving, setIsSaving] = useState(false);
  const [draft, drafting] = useDraft(path, parts);
  const undecided = undecidedIn(parts, draft);
  const places = usePlaces(parts, undecided[0]);
  const { clashes, current, show, putCaret } = places;
  const unwritable = useMemo(() => unwritableIn(writtenIn(draft), encoding), [draft, encoding]);
  const canSave = undecided.length === 0 && unwritable.length === 0 && isSaving === false;

  const save = async () => {
    if (canSave === false) {
      return;
    }
    setIsSaving(true);
    const text = compose(parts, draft, lineEnding);
    const isResolved = await changes.composeConflict({ path, text, version });
    setIsSaving(false);
    // Chi intanto ha scritto altro resta qui: passando oltre non si accorgerebbe che manca.
    if (isResolved === true && drafting.read() === draft) {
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
      putCaret(index, changeEnd(textIn(draft), textIn(next)));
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
      <WrittenNotice path={path} status={status} isWrittenByHand={content.isWrittenByHand} />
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
      <Panes content={content} path={path} draft={draft} drafting={drafting} places={places} />
      <ComposerFooter
        undecided={undecided.length}
        unwritable={unwritable}
        isSaving={isSaving}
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

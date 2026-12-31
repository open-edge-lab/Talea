import { type RefObject, useEffect, useRef } from 'react';
import { isForInputMethod } from '../state/input-method';

/** Ciò che si può fare da tastiera in tutto l'editor. */
export interface EditorKeys {
  readonly go: (step: 1 | -1) => void;
  readonly save: () => void;
  readonly undo: () => void;
  readonly redo: () => void;
}

/**
 * Tasti che valgono ovunque sia il fuoco. Qui Ctrl+Z riguarda le scelte e il testo: fuori annulla l'ultima
 * operazione, che è tutt'altra cosa.
 */
export function useEditorKeys(panel: RefObject<HTMLElement | null>, keys: EditorKeys): void {
  const latest = useRef(keys);
  useEffect(() => {
    latest.current = keys;
  });
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const action = actionOf(event, isInside(panel.current, event.target));
      if (action === null || document.querySelector('dialog[open]') !== null) {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      // Salvato un file si passa al prossimo: tenendo premuto si salverebbe anche quello.
      if (action !== 'save' || event.repeat === false) {
        run(latest.current, action);
      }
    };
    // Anche dal menu della finestra, dove c'è.
    const onBeforeInput = (event: InputEvent) => {
      const isUndo = event.inputType === 'historyUndo';
      if (isUndo === true || event.inputType === 'historyRedo') {
        event.preventDefault();
        run(latest.current, isUndo === true ? 'undo' : 'redo');
      }
    };
    const element = panel.current;
    document.addEventListener('keydown', onKeyDown, true);
    element?.addEventListener('beforeinput', onBeforeInput);
    return () => {
      document.removeEventListener('keydown', onKeyDown, true);
      element?.removeEventListener('beforeinput', onBeforeInput);
    };
  }, [panel]);
}

type Action = 'next' | 'previous' | 'save' | 'undo' | 'redo';

const FIELDS = [HTMLInputElement, HTMLTextAreaElement, HTMLSelectElement];

function run(keys: EditorKeys, action: Action): void {
  switch (action) {
    case 'next':
      keys.go(1);
      break;
    case 'previous':
      keys.go(-1);
      break;
    default:
      keys[action]();
  }
}

function actionOf(event: KeyboardEvent, isInEditor: boolean): Action | null {
  const { key, altKey, shiftKey, target } = event;
  const isCommand = event.ctrlKey || event.metaKey;
  if (isForInputMethod(event) === true) {
    return null;
  }
  if (altKey === true && isCommand === false && shiftKey === false) {
    if (isInEditor === false && FIELDS.some((field) => target instanceof field) === true) {
      // In un menu a tendina Alt+↓ apre l'elenco.
      return null;
    }
    return key === 'ArrowDown' ? 'next' : key === 'ArrowUp' ? 'previous' : null;
  }
  if (isCommand === false || altKey === true || isInEditor === false) {
    return null;
  }
  switch (key.toLowerCase()) {
    case 'enter':
      return 'save';
    case 'z':
      return shiftKey === true ? 'redo' : 'undo';
    case 'y':
      return 'redo';
    default:
      return null;
  }
}

/** Anche quando nulla ha il fuoco: l'editor occupa quasi tutta la schermata. */
function isInside(panel: HTMLElement | null, target: EventTarget | null): boolean {
  return target === document.body || (target instanceof Node && panel?.contains(target) === true);
}

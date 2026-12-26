import { type KeyboardEvent, type MouseEvent, type ReactNode, useContext } from 'react';
import { useStore } from 'zustand';
import type { LineKey } from './choice';
import { type Choosing, ChoosingContext } from './choosing';

interface ChangedLineProps {
  readonly line: LineKey;
  readonly className: string;
  readonly children: ReactNode;
}

/** Riga tolta o aggiunta. Nelle modifiche locali un clic la sceglie. */
export function ChangedLine(props: ChangedLineProps) {
  const choosing = useContext(ChoosingContext);
  return choosing === null ? (
    <div className={props.className} data-change={changeOf(props.line)}>
      {props.children}
    </div>
  ) : (
    <ChoosableLine {...props} choosing={choosing} />
  );
}

function ChoosableLine(props: ChangedLineProps & { readonly choosing: Choosing }) {
  const { line, className, choosing, children } = props;
  const isChosen = useStore(choosing.state, ({ chosen }) => chosen.has(line));
  // Con Tab ci si ferma su una riga sola; fra le altre ci si sposta con le frecce.
  const isCurrent = useStore(choosing.state, ({ current }) => current === line);

  const choose = (event: MouseEvent<HTMLElement>) => {
    if (event.shiftKey === true) {
      choosing.extendTo(line);
      event.currentTarget.focus({ preventScroll: true });
    } else if (window.getSelection()?.isCollapsed !== false) {
      // Trascinando si seleziona del testo da copiare, e la scelta delle righe non cambia.
      choosing.toggle(line);
    }
  };
  return (
    // biome-ignore lint/a11y/useSemanticElements: una riga ha più parti, che una casella non può contenere
    <div
      role="checkbox"
      aria-checked={isChosen}
      tabIndex={isCurrent === true ? 0 : -1}
      data-line={line}
      data-change={changeOf(line)}
      className={`${className} code-choosable`}
      // Con Maiusc il browser estenderebbe la selezione del testo.
      onMouseDown={(event) => event.shiftKey === true && event.preventDefault()}
      onClick={choose}
      onKeyDown={(event) => followKeys(event, line, choosing)}
    >
      {children}
    </div>
  );
}

function changeOf(line: LineKey): 'added' | 'removed' {
  return line.startsWith('+') ? 'added' : 'removed';
}

/** Spazio sceglie, le frecce passano alla riga cambiata più vicina, con Maiusc scegliendola. */
function followKeys(event: KeyboardEvent, line: LineKey, choosing: Choosing): void {
  if (event.key === ' ') {
    event.preventDefault();
    choosing.toggle(line);
    return;
  }
  const step = event.key === 'ArrowDown' ? 1 : event.key === 'ArrowUp' ? -1 : 0;
  const next = choosing.all[choosing.all.indexOf(line) + step];
  if (step === 0 || next === undefined) {
    return;
  }
  event.preventDefault();
  if (event.shiftKey === true) {
    choosing.extendTo(line);
    choosing.extendTo(next);
  } else {
    choosing.state.setState({ current: next });
  }
  const page = event.currentTarget.closest('.code');
  page?.querySelector<HTMLElement>(`[data-line="${next}"]`)?.focus();
}

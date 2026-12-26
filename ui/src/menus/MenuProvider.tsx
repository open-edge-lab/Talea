import { createContext, type ReactNode, useCallback, useContext, useState } from 'react';
import { MenuPanel } from './MenuPanel';
import type { MenuSubject } from './menu-subject';
import { useMenuEntries } from './use-menu-entries';

/** Dove aprire il menu: di solito un evento del mouse. */
interface Place {
  readonly clientX: number;
  readonly clientY: number;
}

type OpenMenu = (place: Place, subject: MenuSubject) => void;

interface CurrentMenu {
  readonly x: number;
  readonly y: number;
  readonly subject: MenuSubject;
}

const MenuContext = createContext<OpenMenu>(() => {});

/** Apre il menu di ciò che è stato indicato. La funzione resta sempre la stessa. */
export function useMenu(): OpenMenu {
  return useContext(MenuContext);
}

export function MenuProvider(props: { readonly children: ReactNode }) {
  const [current, setCurrent] = useState<CurrentMenu | null>(null);
  const open = useCallback<OpenMenu>(({ clientX: x, clientY: y }, subject) => {
    setCurrent({ x, y, subject });
  }, []);
  const close = useCallback(() => setCurrent(null), []);
  return (
    <MenuContext value={open}>
      {props.children}
      {current !== null && <SubjectMenu {...current} onClose={close} />}
    </MenuContext>
  );
}

function SubjectMenu(props: CurrentMenu & { readonly onClose: () => void }) {
  const { x, y, subject, onClose } = props;
  const entries = useMenuEntries(subject);
  return (
    entries.length > 0 && (
      <MenuPanel title={titleOf(subject)} entries={entries} x={x} y={y} onClose={onClose} />
    )
  );
}

function titleOf(subject: MenuSubject): string {
  switch (subject.kind) {
    case 'local_branch':
    case 'tag':
      return subject.name;
    case 'remote_branch':
      return `${subject.remote}/${subject.name}`;
    case 'stash':
      return subject.message;
    case 'work_tree':
      return subject.folder;
    case 'commit':
      return `${subject.commit.slice(0, 7)} ${subject.subject}`;
  }
}

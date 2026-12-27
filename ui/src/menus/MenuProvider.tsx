import { createContext, type ReactNode, useCallback, useContext, useMemo, useState } from 'react';
import { useWorkspace } from '../workspace/context';
import { MenuPanel } from './MenuPanel';
import { type MenuSubject, otherBranchOf, type Relation } from './menu-subject';
import { useMenuEntries } from './use-menu-entries';

/** Quanto si aspetta di sapere come sono messi due branch: oltre, il menu si apre comunque. */
const PATIENCE_MS = 150;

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
  readonly relation: Relation;
}

const MenuContext = createContext<OpenMenu>(() => {});

/** Apre il menu di ciò che è stato indicato. La funzione resta sempre la stessa. */
export function useMenu(): OpenMenu {
  return useContext(MenuContext);
}

export function MenuProvider(props: { readonly children: ReactNode }) {
  const [current, setCurrent] = useState<CurrentMenu | null>(null);
  const readRelation = useRelation();
  const open = useMemo<OpenMenu>(() => {
    let asked = 0;
    return ({ clientX: x, clientY: y }, subject) => {
      asked += 1;
      const mine = asked;
      void readRelation(subject).then((relation) => {
        // Nel frattempo se ne può essere chiesto un altro.
        if (mine === asked) {
          setCurrent({ x, y, subject, relation });
        }
      });
    };
  }, [readRelation]);
  const close = useCallback(() => setCurrent(null), []);
  return (
    <MenuContext value={open}>
      {props.children}
      {current !== null && <SubjectMenu {...current} onClose={close} />}
    </MenuContext>
  );
}

/** Quanto il branch corrente dista da quello di cui si apre il menu. */
function useRelation(): (subject: MenuSubject) => Promise<Relation> {
  const { transport, repository } = useWorkspace();
  return useCallback(
    async (subject) => {
      const branch = otherBranchOf(subject);
      if (branch === null) {
        return null;
      }
      const reading = transport.call('refs.relation', { repository: repository.id, branch });
      const tooLate = new Promise<null>((resolve) => {
        setTimeout(() => resolve(null), PATIENCE_MS);
      });
      const relation = await Promise.race([reading, tooLate]);
      return relation?.ok === true ? relation.value : null;
    },
    [transport, repository],
  );
}

function SubjectMenu(props: CurrentMenu & { readonly onClose: () => void }) {
  const { x, y, subject, relation, onClose } = props;
  const entries = useMenuEntries(subject, relation);
  return (
    entries.length > 0 && (
      <MenuPanel title={titleOf(subject)} entries={entries} x={x} y={y} onClose={onClose} />
    )
  );
}

function titleOf(subject: MenuSubject): string {
  switch (subject.kind) {
    case 'local_branch':
    case 'remote':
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
    case 'drop':
      return subject.title;
  }
}

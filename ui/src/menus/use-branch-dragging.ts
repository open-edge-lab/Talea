import { type DragEvent, useState } from 'react';
import { nameOfBranch } from '../changes/history-actions';
import { useChanges } from '../workspace/context';
import { useMenu } from './MenuProvider';
import { branchOf, type MenuSubject } from './menu-subject';

/** Branch che si sta trascinando. Il browser non lo rivela finché non lo si lascia. */
let dragged: MenuSubject | null = null;

/**
 * Permette di trascinare un branch su un altro: dove lo si lascia si apre un menu con ciò che si può fare
 * fra quei due. Uno dei due deve essere quello corrente.
 */
export function useBranchDragging(subject: MenuSubject) {
  const openMenu = useMenu();
  const changes = useChanges();
  const [isTarget, setIsTarget] = useState(false);
  const branch = branchOf(subject);

  const accepts = () =>
    branch !== null && dragged !== null && isSameBranch(subject, dragged) === false;

  return {
    draggable: branch !== null,
    'data-drop-target': isTarget,
    onDragStart: (event: DragEvent) => {
      dragged = subject;
      event.dataTransfer.effectAllowed = 'link';
      event.dataTransfer.setData('text/plain', branch === null ? '' : nameOfBranch(branch));
    },
    onDragOver: (event: DragEvent) => {
      if (accepts() === true) {
        event.preventDefault();
        setIsTarget(true);
      }
    },
    onDragLeave: () => setIsTarget(false),
    onDrop: (event: DragEvent) => {
      event.preventDefault();
      setIsTarget(false);
      const from = dragged === null ? null : branchOf(dragged);
      if (branch === null || from === null) {
        return;
      }
      const title = `${nameOfBranch(from)} → ${nameOfBranch(branch)}`;
      if (isCurrent(subject) === true) {
        openMenu(event, { kind: 'drop', other: from, title });
      } else if (dragged !== null && isCurrent(dragged) === true) {
        openMenu(event, { kind: 'drop', other: branch, title });
      } else {
        changes.explainDragging();
      }
    },
    onDragEnd: () => {
      dragged = null;
      setIsTarget(false);
    },
  };
}

function isCurrent(subject: MenuSubject): boolean {
  return subject.kind === 'local_branch' && subject.isCurrent;
}

function isSameBranch(one: MenuSubject, other: MenuSubject): boolean {
  const [first, second] = [branchOf(one), branchOf(other)];
  return first !== null && second !== null && first.kind === second.kind
    ? nameOfBranch(first) === nameOfBranch(second)
    : false;
}

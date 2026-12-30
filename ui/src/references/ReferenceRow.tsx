import type { ReactNode } from 'react';
import { Icon, type IconName } from '../components/Icon';
import type { BranchDistance } from '../generated/api';
import { useMessages } from '../i18n/language';
import { useMenu } from '../menus/MenuProvider';
import { useBranchDragging } from '../menus/use-branch-dragging';
import { useActions, useChanges, useWorkspaceState } from '../workspace/context';
import type { PanelRow, ReferenceItem, SectionKind } from './rows';

export const REFERENCE_ROW_HEIGHT = 28;
const INDENT = 14;
/** Più righe di così in un suggerimento non le legge nessuno. */
const MOST_EXPLAINED = 12;
const ICONS: Readonly<Record<SectionKind, IconName>> = {
  branches: 'branch',
  remotes: 'branch',
  workTrees: 'folder',
  stashes: 'stash',
  tags: 'tag',
};

export function ReferenceRow(props: {
  readonly row: PanelRow;
  readonly top: number;
  /** Vero durante una ricerca: accanto ai titoli conta quanti sono i risultati. */
  readonly isFiltering: boolean;
  /** Colore della linea nel grafo, se si conosce. */
  readonly color: number | undefined;
  readonly onToggle: (key: string) => void;
}) {
  const { row, top, onToggle } = props;
  const messages = useMessages();
  switch (row.kind) {
    case 'section':
      return (
        <>
          <Group
            row={row}
            top={top}
            padding={8}
            onToggle={onToggle}
            // A destra c'è il posto per aggiungerne uno.
            className={row.key === 'remotes' ? 'pr-9 font-[650]' : 'pr-3 font-[650]'}
          >
            {messages.references.sections[row.key]}
            <span className="ml-auto font-normal text-muted">
              {props.isFiltering === true
                ? messages.references.found(row.found, row.total)
                : messages.number(row.total)}
            </span>
          </Group>
          {row.key === 'remotes' && <AddRemote top={top} />}
        </>
      );
    case 'remote':
      return <RemoteRow row={row} top={top} onToggle={onToggle} />;
    case 'folder':
      return (
        <Group row={row} top={top} padding={indent(row.depth)} onToggle={onToggle} className="pr-3">
          <span className="truncate text-muted">{row.name}</span>
        </Group>
      );
    case 'reference':
      return <Reference row={row} top={top} color={props.color} />;
  }
}

function indent(depth: number): number {
  return 12 + depth * INDENT;
}

function Group(props: {
  readonly row: Extract<PanelRow, { kind: 'section' | 'folder' }>;
  readonly top: number;
  readonly padding: number;
  readonly className: string;
  readonly onToggle: (key: string) => void;
  readonly children: ReactNode;
}) {
  const { row, top, padding, className, onToggle } = props;
  return (
    <button
      type="button"
      aria-expanded={row.isOpen}
      onClick={() => onToggle(row.key)}
      className={`panel-row text-left hover:bg-selected ${className}`}
      style={{ top, paddingLeft: padding }}
    >
      <Icon name={row.isOpen === true ? 'down' : 'right'} isSmall />
      {props.children}
    </button>
  );
}

/** Accanto al titolo della sezione: il pulsante che la apre non ne può contenere un altro. */
function AddRemote(props: { readonly top: number }) {
  const { settings } = useMessages().remotes;
  const changes = useChanges();
  return (
    <button
      type="button"
      title={settings.addRemote.title}
      aria-label={settings.addRemote.title}
      onClick={() => void changes.addRemote()}
      className="add-remote"
      style={{ top: props.top }}
    >
      <Icon name="plus" isSmall />
    </button>
  );
}

function RemoteRow(props: {
  readonly row: Extract<PanelRow, { kind: 'remote' }>;
  readonly top: number;
  readonly onToggle: (key: string) => void;
}) {
  const { row, top, onToggle } = props;
  const { name, url, leftOut } = row;
  const { settings } = useMessages().remotes;
  const openMenu = useMenu();
  const others = leftOut.length - MOST_EXPLAINED;
  return (
    <button
      type="button"
      aria-expanded={row.isOpen}
      title={[
        url ?? settings.gone,
        ...leftOut.slice(0, MOST_EXPLAINED).map(settings.whyLeftOut),
        ...(others > 0 ? [settings.othersLeftOut(others)] : []),
      ].join('\n')}
      onClick={() => onToggle(row.key)}
      onContextMenu={(event) => {
        event.preventDefault();
        if (url !== null) {
          openMenu(event, { kind: 'remote', name });
        }
      }}
      className="panel-row pr-3 text-left hover:bg-selected"
      style={{ top, paddingLeft: indent(1) }}
    >
      <Icon name={row.isOpen === true ? 'down' : 'right'} isSmall />
      <span className="truncate">{name}</span>{' '}
      {/* Lo spazio non si vede: serve a chi ascolta il nome del pulsante. */}
      {row.isEmpty === true && <span className="reference-note">{settings.nothingYet}</span>}
      {leftOut.length > 0 && (
        <span className="reference-note ml-auto">{settings.leftOut(leftOut.length)}</span>
      )}
    </button>
  );
}

function Reference(props: {
  readonly row: Extract<PanelRow, { kind: 'reference' }>;
  readonly top: number;
  readonly color: number | undefined;
}) {
  const actions = useActions();
  const { item, label, depth } = props.row;
  const { commit, branch, subject } = item;
  const openMenu = useMenu();
  const changes = useChanges();
  const dragging = useBranchDragging(subject);
  const isHidden = useWorkspaceState((state) => branch !== null && state.hidden.has(branch));
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: il menu si apre anche dal pulsante che contiene
    <div
      className="panel-row reference"
      style={{ top: props.top, paddingLeft: indent(depth) }}
      data-current={item.isCurrent}
      data-hidden={isHidden}
      {...dragging}
      onContextMenu={(event) => {
        event.preventDefault();
        openMenu(event, subject);
      }}
    >
      <span data-lane={props.color} className="reference-icon">
        <Icon name={ICONS[item.section]} />
      </span>
      <button
        type="button"
        title={item.name}
        disabled={commit === null}
        onClick={() => commit !== null && void actions.goTo(commit)}
        onDoubleClick={() => {
          if (subject.kind === 'local_branch' && subject.isCurrent === false) {
            void changes.switchTo(subject.name);
          } else if (subject.kind === 'remote_branch') {
            void changes.switchToRemote(subject.remote, subject.name);
          }
        }}
        className="min-w-0 flex-1 truncate text-left"
      >
        {label}
      </button>
      <Note item={item} />
      {branch !== null && <Visibility branch={branch} isHidden={isHidden} />}
    </div>
  );
}

function Note(props: { readonly item: ReferenceItem }) {
  const messages = useMessages();
  const { distance, workTreeBranch } = props.item;
  if (workTreeBranch !== null) {
    return <span className="reference-note max-w-2/5 truncate">{workTreeBranch}</span>;
  }
  const text = distance === null ? '' : shortDistance(distance);
  return (
    distance !== null &&
    text !== '' && (
      <span
        className="reference-note"
        title={messages.references.distance(distance.ahead, distance.behind)}
      >
        {text}
      </span>
    )
  );
}

/** Per esempio `↑2 ↓1`; vuoto se il branch è allineato. */
export function shortDistance({ ahead, behind }: BranchDistance): string {
  return [ahead > 0 ? `↑${ahead}` : '', behind > 0 ? `↓${behind}` : '']
    .filter((part) => part !== '')
    .join(' ');
}

/** Comandi per vedere un branch da solo o toglierlo dal grafo. */
function Visibility(props: { readonly branch: string; readonly isHidden: boolean }) {
  const { branch, isHidden } = props;
  const actions = useActions();
  const { references } = useMessages();
  const isIsolated = useWorkspaceState((state) => state.isolated === branch);
  const isolateLabel = isIsolated === true ? references.showAll : references.isolate;
  const hideLabel = isHidden === true ? references.show : references.hide;
  return (
    <span className="reference-visibility">
      <button
        type="button"
        title={isolateLabel}
        aria-label={isolateLabel}
        aria-pressed={isIsolated}
        onClick={() => actions.isolate(isIsolated === true ? null : branch)}
      >
        <Icon name="isolate" />
      </button>
      <button
        type="button"
        title={hideLabel}
        aria-label={hideLabel}
        aria-pressed={isHidden}
        onClick={() => actions.toggleHidden(branch)}
      >
        <Icon name="hide" />
      </button>
    </span>
  );
}

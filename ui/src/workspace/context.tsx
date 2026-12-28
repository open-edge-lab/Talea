import { createContext, type ReactNode, useContext } from 'react';
import { useStore } from 'zustand';
import type { ChangesState } from '../changes/changes-state';
import type { ChangesActions } from '../changes/changes-store';
import type { Repository } from '../generated/api';
import type { HistoryState } from '../history/history-store';
import { LateRefusal } from '../questions/late-refusal';
import type { Transport } from '../transport/transport';
import type { WorkspaceState } from './workspace-state';
import type { WorkspaceActions, WorkspaceStore } from './workspace-store';

/** Ciò che serve a ogni parte della schermata di un repository aperto. */
export interface WorkspaceContext {
  readonly transport: Transport;
  readonly repository: Repository;
  readonly store: WorkspaceStore;
  /** Apre un altro repository al posto di questo. È vero se è riuscito. */
  readonly openRepository: (path: string) => Promise<boolean>;
}

const Context = createContext<WorkspaceContext | null>(null);

export function WorkspaceProvider(props: {
  readonly value: WorkspaceContext;
  readonly children: ReactNode;
}) {
  const { report } = props.value.store.changes.actions;
  return (
    <Context value={props.value}>
      <LateRefusal value={report}>{props.children}</LateRefusal>
    </Context>
  );
}

export function useWorkspace(): WorkspaceContext {
  const context = useContext(Context);
  if (context === null) {
    throw new Error('This component needs an open repository');
  }
  return context;
}

export function useActions(): WorkspaceActions {
  return useWorkspace().store.actions;
}

/** Parte dello stato: il componente si ridisegna solo quando cambia quella. */
export function useWorkspaceState<T>(select: (state: WorkspaceState) => T): T {
  return useStore(useWorkspace().store.state, select);
}

export function useChanges(): ChangesActions {
  return useWorkspace().store.changes.actions;
}

export function useChangesState<T>(select: (state: ChangesState) => T): T {
  return useStore(useWorkspace().store.changes.state, select);
}

export function useHistoryState<T>(select: (state: HistoryState) => T): T {
  return useStore(useWorkspace().store.history.state, select);
}

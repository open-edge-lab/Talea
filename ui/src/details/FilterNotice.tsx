import { useMemo } from 'react';
import type { WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { TrustButton } from '../workspace/TrustButton';
import { useFilters } from '../workspace/use-filters';

/** Bastano pochi file per sapere quali filtri sono in gioco. */
const MOST_PATHS = 1000;

/**
 * Spiega perché dei file possono sembrare modificati senza esserlo: passano da un programma, come Git
 * LFS, che resta spento finché l'utente non si fida del repository.
 */
export function FilterNotice(props: { readonly status: WorkTreeStatus }) {
  const { unstaged } = props.status;
  const { trust: messages } = useMessages();
  const paths = useMemo(() => unstaged.slice(0, MOST_PATHS).map(({ path }) => path), [unstaged]);
  const filters = useFilters(paths);
  if (filters === null || filters.isTrusted === true || filters.names.length === 0) {
    return null;
  }
  return (
    <div className="notice notice-warning mx-4 mb-4 grid justify-items-start gap-2.5">
      <p>{messages.sleepingFilters(filters.names)}</p>
      <TrustButton isTrusted={false} />
    </div>
  );
}

import { useMemo } from 'react';
import { Revealed } from '../components/Revealed';
import type { Program, WorkTreeStatus } from '../generated/api';
import { useMessages } from '../i18n/language';
import { TrustButton } from '../workspace/TrustButton';
import { usePrograms } from '../workspace/use-programs';

/** Bastano pochi file per sapere se c'è un filtro in gioco. */
const MOST_PATHS = 1000;

/**
 * Spiega perché dei file possono sembrare modificati senza esserlo: passano da un programma, come Git
 * LFS, che resta spento finché l'utente non si fida del repository.
 */
export function FilterNotice(props: { readonly status: WorkTreeStatus }) {
  const { unstaged } = props.status;
  const { trust: messages } = useMessages();
  const paths = useMemo(() => unstaged.slice(0, MOST_PATHS).map(({ path }) => path), [unstaged]);
  const programs = usePrograms(paths);
  if (programs === null || programs.isTrusted === true || programs.usesFilters === false) {
    return null;
  }
  const chosen = programs.programs.filter(({ isFromRepository }) => isFromRepository);
  return (
    <div className="notice notice-warning mx-4 mb-4 grid justify-items-start gap-2.5">
      <p>{messages.sleepingFilters}</p>
      {chosen.length === 0 ? (
        <p>{messages.onlyYourPrograms}</p>
      ) : (
        <>
          <p>{messages.programsOfRepository}</p>
          <Programs programs={chosen} />
        </>
      )}
      <TrustButton programs={programs.programs} />
    </div>
  );
}

/** Comandi così come sono scritti: chi li ha scelti potrebbe volerne nascondere una parte. */
function Programs(props: { readonly programs: readonly Program[] }) {
  return (
    <ul className="grid max-h-60 w-full gap-1.5 overflow-y-auto">
      {props.programs.map(({ origin, command }) => (
        <li key={`${origin} ${command}`} title={origin}>
          <code className="block rounded-sm bg-surface px-2 py-1 font-mono text-xs break-all whitespace-pre-wrap">
            <Revealed text={command} />
          </code>
        </li>
      ))}
    </ul>
  );
}

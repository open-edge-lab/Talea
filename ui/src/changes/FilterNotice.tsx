import { useMemo } from 'react';
import { chosenPrograms, ProgramList } from '../components/ProgramList';
import type { WorkTreeStatus } from '../generated/api';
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
  const chosen = chosenPrograms(programs.programs);
  return (
    <div className="notice notice-warning mx-4 mb-4 grid justify-items-start gap-2.5">
      <p>{messages.sleepingFilters}</p>
      {chosen.length === 0 ? (
        <p>{messages.onlyYourPrograms}</p>
      ) : (
        <>
          <p>{messages.programsOfRepository}</p>
          <ProgramList programs={chosen} />
        </>
      )}
      <TrustButton programs={programs.programs} />
    </div>
  );
}

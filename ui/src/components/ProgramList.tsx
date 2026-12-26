import type { Program } from '../generated/api';
import { useMessages } from '../i18n/language';
import { Revealed } from './Revealed';

const HOOK = 'hooks/';

/** Programmi scelti dal repository. Quelli dell'utente li conosce già. */
export function chosenPrograms(programs: readonly Program[]): readonly Program[] {
  return programs.filter(({ isFromRepository }) => isFromRepository);
}

/** Comandi così come sono scritti: chi li ha scelti potrebbe volerne nascondere una parte. */
export function ProgramList(props: { readonly programs: readonly Program[] }) {
  const { moments } = useMessages().changing.questions.trust;
  return (
    <ul className="grid max-h-60 w-full gap-1.5 overflow-y-auto">
      {props.programs.map(({ origin, command }) => {
        const moment = origin.startsWith(HOOK) ? moments[origin.slice(HOOK.length)] : undefined;
        return (
          <li key={`${origin} ${command}`} title={origin}>
            {moment !== undefined && <span className="text-muted">{moment}</span>}
            <code className="block rounded-sm bg-surface px-2 py-1 font-mono text-xs break-all whitespace-pre-wrap">
              <Revealed text={command} />
            </code>
          </li>
        );
      })}
    </ul>
  );
}

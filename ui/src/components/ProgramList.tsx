import type { Program } from '../generated/api';
import { useMessages } from '../i18n/language';
import { Revealed } from './Revealed';

const HOOK = 'hooks/';

/** Programmi e impostazioni scelti dal repository. Quelli dell'utente li conosce già. */
export function chosenPrograms(programs: readonly Program[]): readonly Program[] {
  return programs.filter(({ isFromRepository }) => isFromRepository);
}

/** Ciò che il repository ha scelto, diviso fra programmi e impostazioni che possono farne partire altri. */
export function ProgramList(props: { readonly programs: readonly Program[] }) {
  const { trust } = useMessages().changing.questions;
  const chosen = chosenPrograms(props.programs);
  const programs = chosen.filter(({ kind }) => kind === 'program');
  const settings = chosen.filter(({ kind }) => kind === 'setting');
  return (
    <>
      {programs.length > 0 && (
        <>
          <p>{trust.explanation}</p>
          <Commands programs={programs} />
        </>
      )}
      {settings.length > 0 && (
        <>
          <p>{trust.settings}</p>
          <Commands programs={settings} />
        </>
      )}
    </>
  );
}

/** Comandi così come sono scritti: chi li ha scelti potrebbe volerne nascondere una parte. */
function Commands(props: { readonly programs: readonly Program[] }) {
  const { moments } = useMessages().changing.questions.trust;
  return (
    <ul className="grid max-h-60 w-full gap-1.5 overflow-y-auto">
      {props.programs.map(({ kind, origin, command }) => {
        const name = origin.startsWith(HOOK) ? origin.slice(HOOK.length) : origin;
        // Il nome lo sceglie il repository: può essere anche quello di una proprietà di ogni oggetto.
        const moment = Object.hasOwn(moments, name) ? moments[name] : undefined;
        return (
          <li key={`${origin} ${command}`} title={origin}>
            {moment !== undefined && <span className="text-muted">{moment}</span>}
            <code className="block rounded-sm bg-surface px-2 py-1 font-mono text-xs break-all whitespace-pre-wrap">
              <Revealed text={kind === 'setting' ? `${origin} = ${command}` : command} />
            </code>
          </li>
        );
      })}
    </ul>
  );
}

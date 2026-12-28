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
  return (
    <>
      <Commands title={trust.programs} programs={chosen.filter(({ kind }) => kind === 'program')} />
      <Commands title={trust.settings} programs={chosen.filter(({ kind }) => kind === 'setting')} />
    </>
  );
}

/** Comandi così come sono scritti: chi li ha scelti potrebbe volerne nascondere una parte. */
function Commands(props: { readonly title: string; readonly programs: readonly Program[] }) {
  const { title, programs } = props;
  const { trust } = useMessages().changing.questions;
  const { moments } = trust;
  if (programs.length === 0) {
    return null;
  }
  return (
    <section className="grid w-full gap-1.5">
      <h3 className="font-[650]">{title}</h3>
      <ul className="grid max-h-60 gap-1.5 overflow-y-auto">
        {programs.map(({ origin, command }) => {
          const name = origin.startsWith(HOOK) ? origin.slice(HOOK.length) : origin;
          // Il nome lo sceglie il repository: può essere anche quello di una proprietà di ogni oggetto.
          const moment = Object.hasOwn(moments, name) ? moments[name] : undefined;
          return (
            <li key={`${origin} ${command}`} title={origin}>
              <span className="block text-muted wrap-anywhere">
                {moment ?? <Revealed text={origin} />}
              </span>
              <code className="block rounded-sm bg-surface px-2 py-1 font-mono text-xs break-all whitespace-pre-wrap">
                {command === '' ? trust.empty : <Revealed text={command} />}
              </code>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

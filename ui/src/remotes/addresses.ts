import type { Remote } from '../generated/api';

export type AddressProblem = 'empty' | 'invalid';

/** Oltre, il motore non lo accetta. */
const LONGEST = 2048;

/** Per git `programma::indirizzo` è un comando da avviare. */
const PROGRAM = /^[\w.+-]*::/;

/** Le regole di `RemoteAddress` nel motore: qui servono a rispondere subito. */
export function addressProblem(text: string): AddressProblem | null {
  const address = text.trim();
  if (address === '') {
    return 'empty';
  }
  const isInvalid =
    address.length > LONGEST ||
    address.startsWith('-') ||
    /\p{Cc}/u.test(address) ||
    PROGRAM.test(address);
  return isInvalid === true ? 'invalid' : null;
}

/** Ciò che il motore scrive al posto di una password. */
const HIDDEN = /^([a-z+]+:\/\/)[^/@]*\*{3}[^/@]*@/i;

/** Indirizzo da correggere. Se conteneva una password manca chi si collega: scriverci degli asterischi non servirebbe. */
export function editableAddress(url: string): {
  readonly text: string;
  readonly wasHidden: boolean;
} {
  const text = url.replace(HIDDEN, '$1');
  return { text, wasHidden: text !== url };
}

/** Vero se i branch dei due si confonderebbero: `team` e `team/fork`, o `Origin` e `origin`. */
export function isRemoteTaken(name: string, remotes: readonly Remote[]): boolean {
  const wanted = `${name.toLowerCase()}/`;
  return remotes.some((remote) => {
    const known = `${remote.name.toLowerCase()}/`;
    return known.startsWith(wanted) || wanted.startsWith(known);
  });
}

import type { CommitId, PictureId, RepositoryId } from '../generated/api';
import type { Transport } from '../transport/transport';
import { PATIENCE_MS } from './pictures';
import { createWatchedMap } from './watched-map';

/** Scorrendo la storia gli autori cambiano di continuo: si chiede quando ci si ferma. */
export const PAUSE_MS = 150;
/** Quanti se ne chiedono insieme. Il motore non ne accetta di più. */
const AT_ONCE = 120;
/** Un commit non ancora inviato il servizio non lo conosce: si prova con qualche altro dello stesso autore. */
const MOST_TRIES = 5;

/** Che immagine ha chi scrive i commit. git conosce solo il suo indirizzo di posta, di chi sia lo sa il servizio. */
export interface AuthorPictures {
  readonly pictureOf: (email: string) => PictureId | null;
  /** Avvisa quando si sa, e intanto la fa cercare partendo da uno dei suoi commit. */
  readonly watch: (email: string, commit: CommitId, listener: () => void) => () => void;
}

interface Search {
  /** Suoi commit che si vedono, dal più recente. */
  readonly commits: Set<CommitId>;
  tries: number;
}

export function createAuthorPictures(
  transport: Transport,
  repository: RepositoryId,
): AuthorPictures {
  const pictures = createWatchedMap<string, PictureId | null>();
  const searches = new Map<string, Search>();
  /** Fino a quando non si chiede più nulla, perché l'ultima volta non è riuscito. */
  let silentUntil = 0;
  let isBusy = false;

  /** Un commit per ogni autore che si vede e di cui non si sa ancora nulla. Il più vecchio è già sul servizio. */
  const choose = (): Map<CommitId, string> => {
    const chosen = new Map<CommitId, string>();
    for (const [email, search] of searches) {
      const commit = [...search.commits].at(-1);
      if (commit !== undefined && search.tries < MOST_TRIES && chosen.size < AT_ONCE) {
        search.commits.delete(commit);
        search.tries += 1;
        chosen.set(commit, email);
      }
    }
    return chosen;
  };

  const ask = async () => {
    const chosen = choose();
    if (chosen.size === 0) {
      return;
    }
    const commits = [...chosen.keys()];
    const result = await transport.call('picture.of_authors', { repository, commits });
    if (result.ok === false) {
      silentUntil = Date.now() + PATIENCE_MS;
      return;
    }
    if (result.value === null) {
      // Il repository non è su un servizio con un account collegato: non c'è a chi chiedere.
      silentUntil = Number.POSITIVE_INFINITY;
      return;
    }
    for (const { commit, picture } of result.value) {
      const email = chosen.get(commit);
      if (email !== undefined) {
        searches.delete(email);
        pictures.set(email, picture);
      }
    }
    await ask();
  };

  const askSoon = () => {
    if (isBusy === true || Date.now() < silentUntil) {
      return;
    }
    isBusy = true;
    window.setTimeout(async () => {
      await ask();
      isBusy = false;
    }, PAUSE_MS);
  };

  return {
    pictureOf: (email) => pictures.get(email) ?? null,
    watch: (email, commit, listener) => {
      if (pictures.get(email) === undefined) {
        const search = searches.get(email) ?? { commits: new Set(), tries: 0 };
        search.commits.add(commit);
        searches.set(email, search);
        askSoon();
      }
      const stop = pictures.watch(email, listener);
      return () => {
        stop();
        searches.get(email)?.commits.delete(commit);
      };
    },
  };
}

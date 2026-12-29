import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useMemo,
  useSyncExternalStore,
} from 'react';
import type { CommitId, PictureId, RepositoryId } from '../generated/api';
import { useAccounts } from './accounts';
import { type AuthorPictures, createAuthorPictures } from './author-pictures';

/** Manca finché nessun account è collegato: allora restano le iniziali, e non si chiede nulla a nessuno. */
const Context = createContext<AuthorPictures | null>(null);

/** Riconosce chi scrive i commit di un repository. Collegando un altro account si ricomincia. */
export function AuthorsProvider(props: {
  readonly repository: RepositoryId;
  readonly children: ReactNode;
}) {
  const { repository } = props;
  const accounts = useAccounts();
  const authors = useMemo(() => {
    const { list, transport } = accounts;
    const isSomebodyConnected = list.kind === 'ready' && list.value.length > 0;
    return isSomebodyConnected === true ? createAuthorPictures(transport, repository) : null;
  }, [accounts, repository]);
  return <Context value={authors}>{props.children}</Context>;
}

const nothingToStop = () => undefined;

/** L'immagine di chi ha scritto un commit, appena si conosce. */
export function useAuthorPicture(email: string, commit: CommitId): PictureId | null {
  const authors = useContext(Context);
  const watch = useCallback(
    (listener: () => void) =>
      authors === null || email === '' ? nothingToStop : authors.watch(email, commit, listener),
    [authors, email, commit],
  );
  return useSyncExternalStore(watch, () => authors?.pictureOf(email) ?? null);
}

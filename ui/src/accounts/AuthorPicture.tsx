import type { CommitId } from '../generated/api';
import { useAuthorPicture } from './authors';
import { PersonPicture } from './PersonPicture';

/** Chi ha scritto un commit, come lo conosce il servizio in cui sta il progetto. */
export function AuthorPicture(props: {
  readonly name: string;
  readonly email: string;
  readonly commit: CommitId;
}) {
  const { name, email, commit } = props;
  const picture = useAuthorPicture(email, commit);
  return <PersonPicture name={name} picture={picture} size="small" />;
}

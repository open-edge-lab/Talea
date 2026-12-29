import { useCallback, useSyncExternalStore } from 'react';
import type { PictureId } from '../generated/api';
import { useAccounts } from './accounts';
import { hueOf, initialsOf } from './person';

/**
 * L'immagine di una persona, o le sue iniziali se non ne ha una o finché non arriva.
 *
 * Il nome sta già accanto: per chi ascolta la pagina non serve ripeterlo.
 */
export function PersonPicture(props: {
  readonly name: string;
  readonly picture: PictureId | null;
  readonly size?: 'small' | 'medium' | 'large';
}) {
  const { name, picture, size = 'medium' } = props;
  const source = useSource(picture);
  return (
    <span aria-hidden="true" data-size={size} className="picture" style={{ '--hue': hueOf(name) }}>
      {source === null ? initialsOf(name) : <img src={source} alt="" />}
    </span>
  );
}

const nothingToStop = () => undefined;

function useSource(picture: PictureId | null): string | null {
  const { pictures } = useAccounts();
  const watch = useCallback(
    (listener: () => void) =>
      picture === null ? nothingToStop : pictures.watch(picture, listener),
    [pictures, picture],
  );
  return useSyncExternalStore(watch, () => (picture === null ? null : pictures.sourceOf(picture)));
}

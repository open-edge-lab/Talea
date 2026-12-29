import { hueOf, initialsOf } from './person';

/** Le iniziali di una persona. Il nome sta già accanto: per chi ascolta la pagina non serve ripeterlo. */
export function PersonPicture(props: {
  readonly name: string;
  readonly size?: 'small' | 'medium' | 'large';
}) {
  const { name, size = 'medium' } = props;
  return (
    <span aria-hidden="true" data-size={size} className="picture" style={{ '--hue': hueOf(name) }}>
      {initialsOf(name)}
    </span>
  );
}

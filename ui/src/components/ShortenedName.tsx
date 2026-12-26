/** Nome con cartelle: se manca spazio si accorciano quelle, perché conta di più la fine. */
export function ShortenedName(props: { readonly name: string }) {
  const start = props.name.lastIndexOf('/') + 1;
  return (
    <span className="flex min-w-0">
      {start > 0 && <span className="min-w-0 truncate">{props.name.slice(0, start)}</span>}
      <span className="max-w-full shrink-0 truncate">{props.name.slice(start)}</span>
    </span>
  );
}

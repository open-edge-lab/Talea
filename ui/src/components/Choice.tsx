/** Scelta fra poche alternative, tutte in vista. */
export function Choice<T extends string>(props: {
  readonly label: string;
  readonly options: readonly { readonly value: T; readonly label: string }[];
  readonly value: T;
  readonly onChange: (value: T) => void;
}) {
  return (
    <fieldset className="inline-flex rounded-[5px] border border-line bg-surface p-0.5">
      <legend className="sr-only">{props.label}</legend>
      {props.options.map(({ value, label }) => (
        <button
          key={value}
          type="button"
          aria-pressed={value === props.value}
          onClick={() => props.onChange(value)}
          className="h-6 rounded-[3px] px-2.5 whitespace-nowrap aria-pressed:bg-selected aria-pressed:font-semibold"
        >
          {label}
        </button>
      ))}
    </fieldset>
  );
}

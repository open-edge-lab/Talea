import { type ReactNode, useState } from 'react';
import { useMessages } from '../i18n/language';
import { type NameProblem, nameProblem, toReferenceName } from './names';

/** Nome di un branch o di un tag, con il motivo se non va bene. */
export function NameField(props: {
  readonly label: string;
  readonly placeholder?: string;
  readonly initial?: string;
  /** Problemi che dipendono dagli altri nomi. */
  readonly check: (name: string) => NameProblem | null;
  /** Che cosa succede con quel nome, se va bene. */
  readonly hint?: (name: string) => string | null;
}) {
  const { label, placeholder, initial = '', check, hint } = props;
  const { problems } = useMessages().changing.questions;
  const [text, setText] = useState(initial);
  const name = toReferenceName(text);
  const problem = nameProblem(name) ?? check(name);
  // Finché non si è scritto nulla non c'è nulla da correggere.
  const isShown = problem !== null && problem !== 'empty' && text !== initial;
  const explanation = problem === null ? (hint?.(name) ?? null) : null;
  return (
    <Field label={label}>
      <input
        name="name"
        value={text}
        onChange={(event) => {
          setText(event.target.value);
          event.target.setCustomValidity('');
        }}
        // Il browser non invia un modulo con un campo che si dichiara non valido.
        ref={(input) => input?.setCustomValidity(problem === null ? '' : problems[problem])}
        placeholder={placeholder}
        aria-invalid={isShown}
        autoComplete="off"
        spellCheck={false}
        className="field"
      />
      {isShown === true && <span className="text-removed">{problems[problem]}</span>}
      {explanation !== null && <span className="text-muted">{explanation}</span>}
    </Field>
  );
}

export function Field(props: { readonly label: string; readonly children: ReactNode }) {
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: il campo è fra i figli
    <label className="grid gap-1">
      {props.label}
      {props.children}
    </label>
  );
}

export function textOf(form: FormData, field: string): string {
  const value = form.get(field);
  return typeof value === 'string' ? value : '';
}

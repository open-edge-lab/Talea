import { Dialog } from '../components/Dialog';
import { LANGUAGES, useLanguage, useMessages } from '../i18n/language';
import { Field } from '../questions/NameField';
import { APPEARANCES, useAppearance } from '../theme';

/** Lingua e aspetto. Ogni scelta vale subito, senza salvare. */
export function SettingsDialog(props: { readonly onClose: () => void }) {
  const { settings } = useMessages();
  const [language, setLanguage] = useLanguage();
  const [appearance, setAppearance] = useAppearance();
  return (
    <Dialog title={settings.title} onClose={props.onClose}>
      <Field label={settings.language}>
        <Select
          value={language}
          options={LANGUAGES.map(({ code, name }) => ({ value: code, name }))}
          onChoose={setLanguage}
        />
      </Field>
      <Field label={settings.appearance}>
        <Select
          value={appearance}
          options={APPEARANCES.map((value) => ({ value, name: settings.appearances[value] }))}
          onChoose={setAppearance}
        />
      </Field>
      <div className="mt-1.5 flex justify-end">
        <button type="button" onClick={props.onClose} className="button">
          {settings.close}
        </button>
      </div>
    </Dialog>
  );
}

function Select<T extends string>(props: {
  readonly value: T;
  readonly options: readonly { readonly value: T; readonly name: string }[];
  readonly onChoose: (value: T) => void;
}) {
  const { value, options, onChoose } = props;
  return (
    <select
      value={value}
      onChange={(event) => {
        const chosen = options.find((option) => option.value === event.target.value);
        if (chosen !== undefined) {
          onChoose(chosen.value);
        }
      }}
      className="field"
    >
      {options.map((option) => (
        <option key={option.value} value={option.value}>
          {option.name}
        </option>
      ))}
    </select>
  );
}

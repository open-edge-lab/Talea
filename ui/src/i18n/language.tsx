import { createContext, type ReactNode, useContext, useEffect } from 'react';
import { usePreference } from '../state/use-preference';
import { en } from './en';
import { it } from './it';
import type { Messages } from './messages';

const TEXTS = { en, it } as const;
export type Language = keyof typeof TEXTS;

/** Le lingue fra cui si sceglie, ognuna con il nome che le dà chi la parla. */
export const LANGUAGES: readonly { readonly code: Language; readonly name: string }[] = [
  { code: 'en', name: 'English' },
  { code: 'it', name: 'Italiano' },
];

/** La lingua scelta dall'utente. Senza una scelta è l'inglese, qualunque sia la lingua del PC. */
export function useLanguage(): readonly [Language, (language: Language) => void] {
  return usePreference<Language>('language', ['en', 'it'], 'en');
}

const MessagesContext = createContext<Messages>(en);

/** Testi nella lingua scelta dall'utente: se la cambia, cambiano subito. */
export function ChosenLanguage(props: { readonly children: ReactNode }) {
  const [language] = useLanguage();
  return <LanguageProvider language={language}>{props.children}</LanguageProvider>;
}

export function LanguageProvider(props: {
  readonly language: Language;
  readonly children: ReactNode;
}) {
  useEffect(() => {
    document.documentElement.lang = props.language;
  }, [props.language]);
  return <MessagesContext value={TEXTS[props.language]}>{props.children}</MessagesContext>;
}

export function useMessages(): Messages {
  return useContext(MessagesContext);
}

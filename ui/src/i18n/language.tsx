import { createContext, type ReactNode, useContext, useEffect } from 'react';
import { en } from './en';
import { it } from './it';
import type { Messages } from './messages';

const LANGUAGES = { en, it } as const;
export type Language = keyof typeof LANGUAGES;

/** Prima lingua disponibile fra quelle preferite dall'utente; altrimenti l'inglese. */
export function chooseLanguage(preferred: readonly string[]): Language {
  for (const tag of preferred) {
    const [language] = tag.toLowerCase().split('-');
    if (language === 'it' || language === 'en') {
      return language;
    }
  }
  return 'en';
}

const MessagesContext = createContext<Messages>(en);

export function LanguageProvider(props: {
  readonly language: Language;
  readonly children: ReactNode;
}) {
  useEffect(() => {
    document.documentElement.lang = props.language;
  }, [props.language]);
  return <MessagesContext value={LANGUAGES[props.language]}>{props.children}</MessagesContext>;
}

export function useMessages(): Messages {
  return useContext(MessagesContext);
}

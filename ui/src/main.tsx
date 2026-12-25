import { createRoot } from 'react-dom/client';
import { App } from './App';
import { chooseLanguage, LanguageProvider } from './i18n/language';
import { applyTheme } from './theme';
import './styles.css';

const root = document.getElementById('root');
if (root === null) {
  throw new Error('The page has no #root element');
}

applyTheme();

// Senza `StrictMode`: in sviluppo monterebbe tutto due volte e consumerebbe subito il codice di
// accesso, che vale una volta sola.
createRoot(root).render(
  <LanguageProvider language={chooseLanguage(navigator.languages)}>
    <App />
  </LanguageProvider>,
);

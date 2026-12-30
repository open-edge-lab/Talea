import { createRoot } from 'react-dom/client';
import { App } from './App';
import { ChosenLanguage } from './i18n/language';
import { startTheme } from './theme';
import './styles.css';

const root = document.getElementById('root');
if (root === null) {
  throw new Error('The page has no #root element');
}

startTheme();

// Senza `StrictMode`: in sviluppo monterebbe tutto due volte e consumerebbe subito il codice di
// accesso, che vale una volta sola.
createRoot(root).render(
  <ChosenLanguage>
    <App />
  </ChosenLanguage>,
);

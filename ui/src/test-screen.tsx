import { render, screen, within } from '@testing-library/react';
import userEvent, { type UserEvent } from '@testing-library/user-event';
import { LanguageProvider } from './i18n/language';
import type { TestEngine } from './test-engine';
import { Workspace } from './workspace/Workspace';

/** Apre l'interfaccia, in italiano, e poi un repository. */
export async function openRepository(engine: TestEngine): Promise<UserEvent> {
  // Prima della pagina: gli appunti finti li prepara lui.
  const user = userEvent.setup();
  render(
    <LanguageProvider language="it">
      <Workspace transport={engine.transport} shell="browser" />
    </LanguageProvider>,
  );
  await user.type(screen.getByLabelText('Cartella del repository'), '/work/app');
  await user.click(screen.getByRole('button', { name: 'Apri' }));
  await screen.findByTestId('head');
  return user;
}

/** Il pannello di destra. */
export function detailsPanel() {
  return within(screen.getByRole('complementary', { name: 'Dettaglio' }));
}

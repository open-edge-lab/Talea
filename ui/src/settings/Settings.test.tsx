import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { ChosenLanguage } from '../i18n/language';
import { startTheme } from '../theme';
import { SettingsButton } from './SettingsButton';

function open() {
  return render(
    <ChosenLanguage>
      <SettingsButton />
    </ChosenLanguage>,
  );
}

describe('settings', () => {
  it('starts in English even on a computer in Italian', () => {
    vi.spyOn(navigator, 'languages', 'get').mockReturnValue(['it-IT', 'it']);
    open();
    expect(screen.getByRole('button', { name: 'Settings' })).toBeTruthy();
    expect(document.documentElement.lang).toBe('en');
  });

  it('changes language at once, and remembers it', async () => {
    const user = userEvent.setup();
    const page = open();
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.selectOptions(screen.getByLabelText('Language'), 'Italiano');
    expect(screen.getByRole('dialog', { name: 'Impostazioni' })).toBeTruthy();
    expect(document.documentElement.lang).toBe('it');

    page.unmount();
    open();
    expect(screen.getByRole('button', { name: 'Impostazioni' })).toBeTruthy();
  });

  it('follows the system until a theme is chosen', async () => {
    const { style } = document.documentElement;
    const user = userEvent.setup();
    startTheme();
    open();
    expect(style.colorScheme).toBe('');
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    const appearance = screen.getByLabelText('Appearance');
    await user.selectOptions(appearance, 'Dark');
    expect(style.colorScheme).toBe('dark');
    await user.selectOptions(appearance, 'Like the system');
    expect(style.colorScheme).toBe('');
  });

  it('closes with its button', async () => {
    const user = userEvent.setup();
    open();
    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.click(screen.getByRole('button', { name: 'Close' }));
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});

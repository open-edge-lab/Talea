import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { LanguageProvider } from '../i18n/language';
import { Revealed } from './Revealed';

function shown(text: string): string | null {
  const { container } = render(
    <LanguageProvider language="it">
      <Revealed text={text} />
    </LanguageProvider>,
  );
  return container.textContent;
}

describe('Revealed', () => {
  it('shows what a command would hide', () => {
    expect(shown('make\u200b test')).toBe('makeU+200B test');
    expect(shown('rm\u00a0-rf \u202ecod.')).toBe('rmU+00A0-rf U+202Ecod.');
    // Fuori dai primi 65536 caratteri, e invisibile ovunque.
    expect(shown('npm\u{e0041} ci')).toBe('npmU+E0041 ci');
    expect(shown('echo\r')).toBe('echoU+000D');
  });

  it('leaves ordinary commands alone', () => {
    const command = 'sh -c "echo è già ok"\n\tgit lfs smudge -- %f';
    expect(shown(command)).toBe(command);
  });
});

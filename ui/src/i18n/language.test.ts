import { describe, expect, it } from 'vitest';
import { chooseLanguage } from './language';

describe('chooseLanguage', () => {
  it.each([
    [['it-IT', 'en-US'], 'it'],
    [['fr-FR', 'it'], 'it'],
    [['EN-gb'], 'en'],
    [['fr', 'de'], 'en'],
    [[], 'en'],
  ])('chooses for %j', (preferred, expected) => {
    expect(chooseLanguage(preferred)).toBe(expected);
  });
});

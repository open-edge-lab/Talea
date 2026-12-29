import { describe, expect, it } from 'vitest';
import { hueOf, initialsOf, nameOf } from './person';

describe('person', () => {
  it('is called by name, if there is one', () => {
    expect(nameOf({ login: 'giulia-ferri', name: 'Giulia Ferri', picture: null })).toBe(
      'Giulia Ferri',
    );
    expect(nameOf({ login: 'giulia-ferri', name: null, picture: null })).toBe('giulia-ferri');
  });

  it.each([
    ['Giulia Ferri', 'GF'],
    ['Giulia Maria Ferri', 'GF'],
    ['giulia-ferri', 'GF'],
    ['Élodie', 'É'],
    ['  (bot) ', 'B'],
    ['😀 Tom', 'T'],
    ['', ''],
  ])('has initials: %s', (name, initials) => {
    expect(initialsOf(name)).toBe(initials);
  });

  it('always has the same colour', () => {
    expect(hueOf('Giulia Ferri')).toBe(hueOf('Giulia Ferri'));
    expect(hueOf('Giulia Ferri')).not.toBe(hueOf('Marco Testa'));
  });
});

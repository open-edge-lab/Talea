import { describe, expect, it } from 'vitest';
import { createDuration } from './durations';

describe('createDuration', () => {
  const duration = createDuration('it');
  // Fra il numero e l'unità c'è uno spazio che non va a capo.
  const plain = (seconds: number) => duration(seconds).replace(/\s/g, ' ');

  it('uses the largest unit that fits', () => {
    expect(plain(40)).toBe('40 s');
    expect(plain(90)).toBe('2 min');
    expect(plain(5400)).toBe('1,5 h');
    expect(plain(0)).toBe('0 s');
  });
});

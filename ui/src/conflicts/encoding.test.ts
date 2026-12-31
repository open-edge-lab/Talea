import { expect, it } from 'vitest';
import { unwritableIn } from './encoding';

it('finds the characters that an old encoding does not have', () => {
  expect(unwritableIn('perché «così», 5 € — “sì”…', 'windows-1252')).toEqual([]);
  expect(unwritableIn('a → b → 漢 🌱', 'windows-1252')).toEqual(['→', '漢', '🌱']);
  expect(unwritableIn('\u0080', 'windows-1252')).toEqual(['\u0080']);
  expect(unwritableIn('→', 'utf-8')).toEqual([]);
});

import { describe, expect, it } from 'vitest';
import { tidy } from './menu-subject';

describe('menu entries', () => {
  it('have separators only between groups', () => {
    const entry = (label: string) => ({ label, run: () => {} });
    const [a, b] = [entry('a'), entry('b')];
    expect(tidy([null, a, null, null, b, null])).toEqual([a, null, b]);
    expect(tidy([null, null])).toEqual([]);
  });
});

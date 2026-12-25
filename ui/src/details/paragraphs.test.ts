import { describe, expect, it } from 'vitest';
import { paragraphs } from './paragraphs';

describe('commit message', () => {
  it.each([
    ['joins wrapped sentences', 'A sentence that was\nwrapped.', 'A sentence that was wrapped.'],
    [
      'joins the lines of each list item',
      'Steps:\n- one that\n  goes on\n- two\n  1. nested\n     item',
      'Steps:\n- one that goes on\n- two\n  1. nested item',
    ],
    ['leaves code alone', '    code\n    more code', '    code\n    more code'],
    ['leaves signatures alone', 'Fixes: #1\nSigned-off-by: A', 'Fixes: #1\nSigned-off-by: A'],
  ])('%s', (_, body, expected) => {
    expect(paragraphs(body)).toEqual([expected]);
  });

  it('separates paragraphs and ignores empty ones', () => {
    expect(paragraphs('One.\n\n\n\nTwo.\n')).toEqual(['One.', 'Two.']);
    expect(paragraphs('\n')).toEqual([]);
  });
});

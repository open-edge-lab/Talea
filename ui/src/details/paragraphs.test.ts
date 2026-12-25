import { describe, expect, it } from 'vitest';
import { paragraphs } from './paragraphs';

describe('commit message', () => {
  it('joins wrapped lines but keeps lists and code', () => {
    const body =
      'A sentence that was\nwrapped.\n\nSteps:\n- one\n- two\n\n    code\n    more code\n\nFixes: #1\nSigned-off-by: A\n';
    expect(paragraphs(body)).toEqual([
      'A sentence that was wrapped.',
      'Steps:\n- one\n- two',
      '    code\n    more code',
      'Fixes: #1\nSigned-off-by: A',
    ]);
  });
});

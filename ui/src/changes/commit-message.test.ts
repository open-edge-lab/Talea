import { describe, expect, it } from 'vitest';
import { joinMessage, splitMessage } from './commit-message';

describe('commit message', () => {
  it('is split and joined without losing anything', () => {
    for (const message of ['Subject', 'Subject\n\nBody', 'Subject\n\nFirst\n\n# Second\n  third']) {
      expect(joinMessage(splitMessage(message))).toBe(message);
    }
  });

  it('separates the description with one empty line', () => {
    expect(joinMessage({ subject: ' Subject ', body: 'Body\n\n' })).toBe('Subject\n\nBody');
    expect(joinMessage({ subject: 'Subject', body: ' \n' })).toBe('Subject');
    expect(splitMessage('\nSubject\nBody')).toEqual({ subject: 'Subject', body: 'Body' });
  });
});

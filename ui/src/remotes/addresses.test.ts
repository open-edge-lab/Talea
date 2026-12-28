import { describe, expect, it } from 'vitest';
import { addressProblem, editableAddress, isRemoteTaken } from './addresses';

describe('addresses', () => {
  it('refuses what git would not take for a repository', () => {
    for (const address of [
      'https://example.com/a.git',
      'git@example.com:a.git',
      '../a',
      '[::1]:a',
    ]) {
      expect(addressProblem(address)).toBeNull();
    }
    const endless = `https://example.com/${'a'.repeat(2048)}`;
    for (const address of ['ext::sh -c x', '::x', '--upload-pack=x', 'a\nb', endless]) {
      expect(addressProblem(address)).toBe('invalid');
    }
    expect(addressProblem('  ')).toBe('empty');
  });

  it('leaves a hidden password out', () => {
    expect(editableAddress('https://***@example.com/a.git')).toEqual({
      text: 'https://example.com/a.git',
      wasHidden: true,
    });
    expect(editableAddress('git@example.com:a.git').wasHidden).toBe(false);
  });

  it('knows which names would be confused', () => {
    const known = { url: 'a', sendsTo: ['a'], updatesBranches: false };
    const remotes = [{ name: 'team/fork', ...known }];
    expect(['team', 'Team/Fork', 'team/fork/x'].every((name) => isRemoteTaken(name, remotes))).toBe(
      true,
    );
    expect(isRemoteTaken('teams', remotes)).toBe(false);
  });
});

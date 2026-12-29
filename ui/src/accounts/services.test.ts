import { describe, expect, it } from 'vitest';
import { isServerAddress, serverName, serviceAt } from './services';

describe('services', () => {
  it.each([
    'https://gitlab.example.com',
    'gitlab.example.com',
    ' https://example.com:8443/gitlab/ ',
    'http://localhost:3000',
  ])('accepts %s', (address) => {
    expect(isServerAddress(address)).toBe(true);
  });

  it.each([
    '',
    'gitlab',
    'http://gitlab.example.com',
    'https://me@example.com',
    'https://example.com?x=1',
    'https://example.com/a b',
    'ssh://example.com',
  ])('does not accept %s', (address) => {
    expect(isServerAddress(address)).toBe(false);
  });

  it('tells which service answers', () => {
    expect(serviceAt('https://github.com/')).toBe('github');
    expect(serviceAt('GitHub.com')).toBe('github');
    expect(serviceAt('https://github.com.example.com')).toBe('gitlab');
    expect(serverName('https://example.com/gitlab')).toBe('example.com/gitlab');
  });
});

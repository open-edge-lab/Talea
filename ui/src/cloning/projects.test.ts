import { describe, expect, it } from 'vitest';
import { looksLikeAddress, matching, type OwnProject } from './use-projects';

const project = (path: string, description = ''): OwnProject => ({
  path,
  description,
  isPrivate: false,
  changedAt: null,
  address: `https://github.com/${path}.git`,
  server: 'https://github.com',
});

describe('projects', () => {
  it('are found by any word of their place or description', () => {
    const projects = [project('serra/firmware', 'Schede dei sensori'), project('serra/sito')];
    const found = (searched: string) => matching(projects, searched).map(({ path }) => path);
    expect(found('')).toEqual(['serra/firmware', 'serra/sito']);
    expect(found('SITO')).toEqual(['serra/sito']);
    expect(found('serra sensori')).toEqual(['serra/firmware']);
    expect(found('firmware sito')).toEqual([]);
  });

  it.each([
    'https://example.com/app.git',
    'git@example.com:team/app.git',
    'D:\\work\\app',
    '/srv/git/app.git',
    '../app',
  ])('%s is an address', (text) => {
    expect(looksLikeAddress(text)).toBe(true);
  });

  it.each(['app', 'team/app', 'my app.v2'])('%s is something to look for', (text) => {
    expect(looksLikeAddress(text)).toBe(false);
  });
});

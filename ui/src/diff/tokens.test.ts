import { parser } from '@lezer/javascript';
import { describe, expect, it } from 'vitest';
import { languageOf } from './languages';
import { piecesOf } from './pieces';
import { tokenize } from './tokens';

describe('syntax colors', () => {
  it('splits tokens that span several lines', () => {
    const lines = ['/* one', '', 'two */ const a = "text";'];
    expect(tokenize(lines, parser)).toEqual([
      [{ from: 0, to: 6, name: 'code-comment' }],
      [],
      [
        { from: 0, to: 6, name: 'code-comment' },
        { from: 7, to: 12, name: 'code-keyword' },
        { from: 17, to: 23, name: 'code-text' },
      ],
    ]);
  });

  it('combines colors with changed words', () => {
    const tokens = [{ from: 0, to: 5, name: 'code-keyword' }];
    const pieces = piecesOf('const value', tokens, [{ from: 3, to: 8 }]);
    expect(pieces).toEqual([
      { text: 'con', name: 'code-keyword', isChanged: false },
      { text: 'st', name: 'code-keyword', isChanged: true },
      { text: ' va', name: null, isChanged: true },
      { text: 'lue', name: null, isChanged: false },
    ]);
  });

  it('knows a language by the extension of the file', async () => {
    expect(languageOf('src/main.unknown')).toBeNull();
    expect(languageOf('src/constructor')).toBeNull();
    for (const path of ['src/App.tsx', 'Program.CS', 'a/b.c/main.rs']) {
      const load = languageOf(path);
      expect(load, path).not.toBeNull();
      expect((await load?.())?.parse('x').length, path).toBe(1);
    }
  });
});

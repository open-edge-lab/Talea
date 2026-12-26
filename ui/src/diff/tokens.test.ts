import { parser } from '@lezer/javascript';
import { describe, expect, it } from 'vitest';
import { tokensOf } from './colors';
import { languageOf } from './languages';
import { piecesOf } from './pieces';
import { tokenize } from './tokens';

describe('syntax colors', () => {
  it('splits tokens that span several lines', () => {
    const lines = ['/* one', '', 'two */ const a = "text";'];
    const colors = tokenize(lines, parser);
    expect(lines.map((_, line) => tokensOf(colors, line))).toEqual([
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
      { text: 'con', name: 'code-keyword', isChanged: false, isHidden: false },
      { text: 'st', name: 'code-keyword', isChanged: true, isHidden: false },
      { text: ' va', name: null, isChanged: true, isHidden: false },
      { text: 'lue', name: null, isChanged: false, isHidden: false },
    ]);
  });

  it('isolates invisible characters that reverse the text', () => {
    const pieces = piecesOf('if (🌱\u202e) {', [], []);
    expect(pieces.map(({ text, isHidden }) => (isHidden === true ? '!' : text))).toEqual([
      'if (🌱',
      '!',
      ') {',
    ]);
  });

  it('knows a language by the extension of the file', async () => {
    expect(languageOf('src/main.unknown')).toBeNull();
    expect(languageOf('src/constructor')).toBeNull();
    expect(languageOf('src/App.TSX')).not.toBeNull();
  });

  it.each([
    ['a.js', 'const a = 1; // text'],
    ['a.tsx', 'const a: number = <b>1</b>;'],
    ['a.json', '{ "a": 1 }'],
    ['a.css', '/* text */ a { color: red }'],
    ['a.html', '<!-- text --><p>x</p>'],
    ['a.xml', '<!-- text --><p a="1" />'],
    ['a.yml', 'a: 1 # text'],
    ['a.md', '# Title'],
    ['a.cpp', 'int main() { return 0; }'],
    ['a.cs', 'public class A { }'],
    ['a.java', 'public class A { }'],
    ['a.rs', 'fn main() { let a = 1; }'],
    ['a.go', 'package main // text'],
    ['a.py', 'def a(): # text'],
    ['a.php', '<?php echo "text";'],
  ])('colors %s', async (path, code) => {
    const parser = await languageOf(path)?.();
    if (parser === undefined) {
      throw new Error(`no language for ${path}`);
    }
    expect(tokensOf(tokenize([code], parser), 0)).not.toEqual([]);
  });
});

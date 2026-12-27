import { describe, expect, it } from 'vitest';
import { shellWord } from './shell-word';

describe('a word of a command', () => {
  it('stays as it is when every terminal reads it that way', () => {
    for (const word of ['--quiet', 'HEAD~2', 'a/città.txt', ':0:a.txt', 'v1.0+rc', '…']) {
      expect(shellWord(word)).toBe(word);
    }
  });

  it('goes between quotes when it has spaces or signs', () => {
    expect(shellWord('my notes.txt')).toBe('"my notes.txt"');
    expect(shellWord("Merge branch 'topic'")).toBe('"Merge branch \'topic\'"');
    expect(shellWord('stash@{0}')).toBe('"stash@{0}"');
    expect(shellWord('x;calc')).toBe('"x;calc"');
    expect(shellWord('x&calc')).toBe('"x&calc"');
    expect(shellWord('C:\\Users\\me\\serra')).toBe('"C:\\Users\\me\\serra"');
    expect(shellWord('')).toBe('""');
  });

  it('never starts another command', () => {
    expect(shellWord('$(calc)')).toBe("'$(calc)'");
    expect(shellWord('`calc`')).toBe("'`calc`'");
    // In cmd le virgolette semplici non proteggono nulla.
    expect(shellWord('$x&calc')).toBe(`'$x'"&"'calc'`);
    expect(shellWord("it's $(calc)")).toBe(`'it'"'"'s $(calc)'`);
    // PowerShell chiude una stringa anche con le virgolette tipografiche.
    expect(shellWord('$x’;calc')).toBe(`'$x'"’"';calc'`);
    expect(shellWord('x”;calc')).toBe("'x”;calc'");
  });

  it('shows what would end the line or the quotes', () => {
    expect(shellWord('a\ncalc')).toBe(`'a'$'\\x0a''calc'`);
    expect(shellWord('say "hi"')).toBe(`'say '$'\\x22''hi'$'\\x22'`);
    expect(shellWord('\\\\server\\share\\')).toBe(`"\\\\\\\\"'server'"\\\\"'share'"\\\\"`);
  });
});

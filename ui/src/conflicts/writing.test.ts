import { describe, expect, it } from 'vitest';
import type { ConflictPart, LineEnding } from '../generated/api';
import { type Clash, compose, type Draft, EMPTY_DRAFT, resultOf, toggleSide, write } from './draft';
import { editableText } from './lines';

/** Un pezzo solo, in cui si scrive come nel campo dell'interfaccia. */
function startWriting(part: ConflictPart, usual: LineEnding, draft: Draft = EMPTY_DRAFT) {
  let now = draft;
  return {
    edit: (change: (text: string) => string) => {
      now = write(now, 0, part, change(editableText(resultOf(part, now.get(0)))), usual);
    },
    text: () => compose([part], now, usual),
  };
}

const same = (...lines: string[]): ConflictPart => ({ kind: 'same', lines });
const clash = (ours: string[], theirs: string[]): Clash => ({
  kind: 'clash',
  ours,
  theirs,
  base: null,
});
const taking = (part: Clash, side: 'ours' | 'theirs') => toggleSide(EMPTY_DRAFT, 0, part, side);

describe('line endings', () => {
  it('stay as they are where nobody writes, and new lines follow their neighbours', () => {
    // Un branch ha convertito il file: si scontrano tutte le righe.
    const part = clash(['a\r\n', 'old\r\n', 'b\r\n'], ['a\n', 'new\n', 'b\n']);
    const theirs = startWriting(part, 'crlf', taking(part, 'theirs'));
    theirs.edit((text) => text.replace('new', 'newer\nmore'));
    expect(theirs.text()).toBe('a\nnewer\nmore\nb\n');
    const ours = startWriting(part, 'lf', taking(part, 'ours'));
    ours.edit(() => 'first\na\nnew\nb');
    expect(ours.text()).toBe('first\r\na\r\nnew\r\nb\r\n');
  });

  it('are those of the part where everything is written again', () => {
    const both = startWriting(clash(['a\r\n'], ['b\n']), 'lf');
    both.edit(() => 'mine\ntoo');
    expect(both.text()).toBe('mine\r\ntoo\r\n');
    const joined: ConflictPart = {
      kind: 'joined',
      from: 'theirs',
      lines: ['1\r\n'],
      other: ['2\n'],
    };
    const again = startWriting(joined, 'lf');
    again.edit((text) => `${text}!`);
    expect(again.text()).toBe('1!\r\n');
  });

  it('come back with a letter typed and deleted, also where the same text appears twice', () => {
    const lines = ['a {\r\n', '}\r\n', '\r\n', 'b {\n', '}\n', '\n', 'c\n'];
    const file = startWriting(same(...lines), 'lf');
    file.edit((text) => `${text}x`);
    file.edit((text) => text.slice(0, -1));
    expect(file.text()).toBe(lines.join(''));
  });

  it('change in no other line of any file', () => {
    let state = 7;
    const below = (count: number) => {
      state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
      return Math.floor((state / 2 ** 32) * count);
    };
    const one = (of: readonly string[]) => of[below(of.length)] as string;
    for (let round = 0; round < 2000; round += 1) {
      const lines = Array.from(
        { length: 2 + below(6) },
        () => one(['', '}', 'a', 'b']) + one(['\n', '\r\n']),
      );
      const at = below(lines.length);
      const changed = (separator: RegExp, text: string) =>
        text.split(separator).map((line, index) => (index === at ? `${line}x` : line));
      const file = startWriting(same(...lines), 'lf');
      file.edit((text) => changed(/\n/, text).join('\n'));
      const expected = lines.map((line, index) =>
        index === at ? line.replace(/(\r?\n)$/, 'x$1') : line,
      );
      expect(file.text()).toBe(expected.join(''));
    }
  });

  it('are added where a last line is no longer the last', () => {
    const part = clash(['o\r\n', 'unix\n'], ['t']);
    const both = toggleSide(taking(part, 'theirs'), 0, part, 'ours');
    expect(compose([part], both, 'crlf')).toBe('t\r\no\r\nunix\n');
    // Quelli di un vecchio Mac ci sono già.
    const old = clash(['o1\ro2\r'], ['t1\rt2\r']);
    expect(compose([old], toggleSide(taking(old, 'ours'), 0, old, 'theirs'), 'lf')).toBe(
      'o1\ro2\rt1\rt2\r',
    );
  });
});

describe('the end of a file', () => {
  it('without a newline stays without', () => {
    const open = startWriting(same('a\r\n', 'b'), 'lf');
    open.edit((text) => `${text}\nmine`);
    expect(open.text()).toBe('a\r\nb\r\nmine');
    open.edit(() => 'a');
    expect(open.text()).toBe('a');
    const undecided = startWriting(clash(['a\n', 'b'], ['c\n']), 'lf');
    undecided.edit(() => 'a\nmine');
    expect(undecided.text()).toBe('a\nmine');
  });

  it('gets the newline that an empty line written there means', () => {
    const open = startWriting(same('a\n', 'b'), 'lf');
    open.edit((text) => `${text}\n`);
    expect(open.text()).toBe('a\nb\n');
  });

  it('keeps what the chosen side decided about it', () => {
    const added: ConflictPart = {
      kind: 'joined',
      from: 'theirs',
      lines: ['b\n', 'c\n'],
      other: ['b'],
    };
    const joined = startWriting(added, 'lf');
    joined.edit((text) => text.replace('c', 'C'));
    expect(joined.text()).toBe('b\nC\n');
    const part = clash(['x\n'], ['y\n', 'z']);
    const theirs = startWriting(part, 'lf', taking(part, 'theirs'));
    theirs.edit((text) => text.replace('y', 'Y'));
    expect(theirs.text()).toBe('Y\nz');
    theirs.edit((text) => text.replace('z', 'Z'));
    expect(theirs.text()).toBe('Y\nZ');
  });
});

describe('empty lines', () => {
  it('are told from no lines', () => {
    const file = startWriting(clash(['a\n'], ['b\n']), 'lf');
    file.edit(() => '\n');
    expect(file.text()).toBe('\n');
    file.edit((text) => `${text}\n`);
    expect(file.text()).toBe('\n\n');
    // Cancellandone una ne resta una.
    file.edit(() => '');
    expect(file.text()).toBe('\n');
    file.edit(() => '');
    expect(file.text()).toBe('');
  });

  it('are not added to whole lines pasted where there is nothing', () => {
    const file = startWriting(clash(['a\n'], ['b\n']), 'lf');
    file.edit(() => 'one\ntwo\n');
    expect(file.text()).toBe('one\ntwo\n');
  });
});

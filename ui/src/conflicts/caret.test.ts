import { describe, expect, it } from 'vitest';
import { caretIn, changeEnd, placeCaret } from './caret';

describe('caret', () => {
  it('goes to a line and a column, and stops where the text ends', () => {
    const field = document.createElement('textarea');
    field.value = 'one\ntwo\n\nlast';
    const put = (line: number, column: number) => {
      placeCaret(field, { line, column });
      return caretIn(field);
    };
    expect(put(1, 2)).toEqual({ line: 1, column: 2 });
    expect(put(0, 9)).toEqual({ line: 0, column: 3 });
    expect(put(2, 4)).toEqual({ line: 2, column: 0 });
    expect(put(Number.POSITIVE_INFINITY, 1)).toEqual({ line: 3, column: 1 });
  });

  it('is found where a text has changed', () => {
    expect(changeEnd('one two', 'one')).toEqual({ line: 0, column: 3 });
    expect(changeEnd('a\nb\nc', 'a\nbeta\nc')).toEqual({ line: 1, column: 4 });
    expect(changeEnd('same', 'same')).toEqual({ line: 0, column: 0 });
  });
});

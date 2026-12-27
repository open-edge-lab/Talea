import { describe, expect, it } from 'vitest';
import { createBytes } from './bytes';

describe('Bytes', () => {
  it('uses the most convenient unit', () => {
    // Lo spazio fra numero e unità dipende dalla lingua.
    const write = (bytes: number) => createBytes('it')(bytes).replace(/\s/g, ' ');
    expect(write(0)).toBe('0 byte');
    expect(write(999)).toBe('999 byte');
    expect(write(1_258_291)).toBe('1,3 MB');
    expect(write(25_600)).toBe('26 kB');
    expect(write(3_000_000_000_000)).toMatch(/3\.?000 GB/);
  });
});

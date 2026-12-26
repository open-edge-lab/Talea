import { describe, expect, it } from 'vitest';
import { createDates } from './dates';

const dates = createDates('it', { today: 'oggi', yesterday: 'ieri' });
const now = new Date(2026, 11, 25, 15, 30);
const at = (...parts: [number, number, number, number, number]) =>
  new Date(...parts).getTime() / 1000;

describe('dates', () => {
  it('shows the time only for the last two days', () => {
    expect(dates.short(at(2026, 11, 25, 9, 5), now)).toBe('oggi 09:05');
    expect(dates.short(at(2026, 11, 24, 23, 59), now)).toBe('ieri 23:59');
    expect(dates.short(at(2026, 11, 23, 9, 5), now)).toBe('23 dic');
    expect(dates.short(at(2024, 1, 3, 9, 5), now)).toBe('3 feb 2024');
  });

  it('knows a commit created after the time was last read', () => {
    expect(dates.short(at(2026, 11, 25, 15, 31), now)).toBe('oggi 15:31');
  });

  it('never calls a future commit today', () => {
    expect(dates.short(at(2026, 11, 25, 18, 0), now)).toBe('25 dic');
  });

  it('chooses the unit that fits the elapsed time', () => {
    expect(dates.elapsed(at(2026, 11, 25, 15, 18), now)).toBe('12 minuti fa');
    expect(dates.elapsed(at(2026, 11, 25, 10, 30), now)).toBe('5 ore fa');
    expect(dates.elapsed(at(2026, 11, 20, 15, 30), now)).toBe('5 giorni fa');
  });
});

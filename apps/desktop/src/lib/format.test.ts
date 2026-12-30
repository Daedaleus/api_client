import { describe, expect, it } from 'vitest';

import {
  MAX_CODE_LINE,
  fitsCodeView,
  formatBytes,
  formatDuration,
  formatElapsed,
  formatExactTime,
} from './format';

describe('formatBytes', () => {
  it('uses the largest fitting unit', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(1023)).toBe('1023 B');
    expect(formatBytes(1024)).toBe('1.0 KB');
    expect(formatBytes(1536)).toBe('1.5 KB');
    expect(formatBytes(5 * 1024 * 1024)).toBe('5.0 MB');
    expect(formatBytes(3 * 1024 ** 4)).toBe('3072.0 GB');
  });
});

describe('formatDuration', () => {
  it('shows milliseconds below a second', () => {
    expect(formatDuration(0)).toBe('0 ms');
    expect(formatDuration(999)).toBe('999 ms');
  });

  it('shows seconds from one second on', () => {
    expect(formatDuration(1000)).toBe('1.00 s');
    expect(formatDuration(1250)).toBe('1.25 s');
  });
});

describe('times of a log', () => {
  it('shows milliseconds', () => {
    expect(formatExactTime(1204)).toMatch(/01[.,]204/);
  });

  it('counts minutes and, from the first on, hours', () => {
    expect(formatElapsed(-5)).toBe('00:00');
    expect(formatElapsed(134_900)).toBe('02:14');
    expect(formatElapsed(3_734_000)).toBe('1:02:14');
  });
});

describe('code view', () => {
  it('takes bodies without very long lines', () => {
    expect(fitsCodeView('')).toBe(true);
    expect(fitsCodeView('{\n  "a": 1\n}')).toBe(true);
    expect(fitsCodeView('x'.repeat(MAX_CODE_LINE))).toBe(true);
    expect(fitsCodeView('x'.repeat(MAX_CODE_LINE + 1))).toBe(false);
    expect(fitsCodeView(`short\n${'y'.repeat(MAX_CODE_LINE + 1)}\nshort`)).toBe(false);
    expect(fitsCodeView('ends with a newline\n')).toBe(true);
  });
});

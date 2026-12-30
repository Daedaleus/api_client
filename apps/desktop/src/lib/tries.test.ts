import { describe, expect, it } from 'vitest';

import { MAX_VALUES, type Measured, type ValuesForm, outliers, valuesOf } from './tries';

function range(from: string, to: string, step = ''): ValuesForm {
  return { kind: 'range', list: '', from, to, step };
}

function list(text: string): ValuesForm {
  return { kind: 'list', list: text, from: '', to: '', step: '' };
}

const TOO_MANY = { key: 'error.values_to_try', args: { max: String(MAX_VALUES) } };
const INVALID = { key: 'tries.invalid_range', args: {} };

describe('valuesOf', () => {
  it('takes one value per line as it is', () => {
    expect(valuesOf(list('a\r\n\n b \n'))).toEqual(['a', ' b ']);
    expect(valuesOf(list('\n'))).toEqual(TOO_MANY);
  });

  it('counts, with steps, zeros in front and long ids', () => {
    expect(valuesOf(range('1', '3'))).toEqual(['1', '2', '3']);
    expect(valuesOf(range('0', '10', '5'))).toEqual(['0', '5', '10']);
    expect(valuesOf(range('099', '101'))).toEqual(['099', '100', '101']);
    expect(valuesOf(range('90071992547409931', '90071992547409932'))).toEqual([
      '90071992547409931',
      '90071992547409932',
    ]);
  });

  it('refuses too many values and what is no range', () => {
    expect(valuesOf(range('1', '1000'))).toHaveLength(MAX_VALUES);
    expect(valuesOf(range('1', '1001'))).toEqual(TOO_MANY);
    expect(valuesOf(range('1', '99999999999999'))).toEqual(TOO_MANY);
    for (const wrong of [range('', '3'), range('3', '1'), range('1', 'x'), range('1', '3', '0')]) {
      expect(valuesOf(wrong)).toEqual(INVALID);
    }
  });
});

describe('outliers', () => {
  const usual = (count: number): Measured[] =>
    Array.from({ length: count }, (_, index) => ({
      status: 404,
      sizeBytes: 100 + (index % 3),
      elapsedMs: 10 + index,
    }));

  it('says nothing about a few results', () => {
    const [first] = outliers([{ status: 200, sizeBytes: 1, elapsedMs: 9000 }, ...usual(2)]);
    expect(first).toEqual({ status: false, size: false, time: false });
  });

  it('finds another status, another size and a slow answer', () => {
    const found = outliers([
      { status: 200, sizeBytes: 5000, elapsedMs: 10 },
      { status: 404, sizeBytes: 900, elapsedMs: 10 },
      { status: 404, sizeBytes: 100, elapsedMs: 900 },
      { status: null, sizeBytes: 0, elapsedMs: 0 },
      ...usual(8),
    ]);
    expect(found.slice(0, 4)).toEqual([
      { status: true, size: false, time: false },
      { status: false, size: true, time: false },
      { status: false, size: false, time: true },
      { status: true, size: false, time: false },
    ]);
    expect(found.slice(4).some(({ status, size, time }) => status || size || time)).toBe(false);
  });
});

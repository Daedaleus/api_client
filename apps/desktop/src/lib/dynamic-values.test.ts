import { describe, expect, it } from 'vitest';

import cases from '../../../../crates/cdog_domain/src/tests/fixtures/dynamic-values.json';
import { dynamicValue } from './variables';

// The same cases as the Rust side (cdog_domain::dynamic), which fills them in when sending.
const made = (name: string) => dynamicValue(name, cases.now, cases.zone);

describe('dynamic values', () => {
  it.each(Object.entries(cases.values))('writes %s', (name, expected) => {
    expect(made(name)).toBe(expected);
  });

  it.each(cases.unknown)('does not know %s', (name) => {
    expect(made(name)).toBeUndefined();
  });

  it('keeps the time of day across the change to and from summer time', () => {
    const at = (iso: string, name: string) => dynamicValue(name, Date.parse(iso), 'Europe/Berlin');
    expect(at('2026-03-28T11:00:00Z', '$now +1d iso')).toBe('2026-03-29T12:00:00+02:00');
    expect(at('2026-10-24T10:00:00Z', '$now +1d iso')).toBe('2026-10-25T12:00:00+01:00');
    // 02:30 does not exist that day, and exists twice in autumn.
    expect(at('2026-03-28T01:30:00Z', '$now +1d iso')).toBe('2026-03-29T03:30:00+02:00');
    expect(at('2026-10-24T00:30:00Z', '$now +1d iso')).toBe('2026-10-25T02:30:00+02:00');
  });

  it('makes random values of the wanted form', () => {
    for (const name of ['$uuid', '$guid', '$randomUUID']) {
      expect(made(name)).toMatch(/^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/);
    }
    expect(Number(made('$randomInt'))).toBeLessThanOrEqual(1000);
    expect(made('$randomInt -2 -2')).toBe('-2');
    expect(made('$randomString')).toMatch(/^[a-z0-9]{16}$/);
    expect(made('$randomString 3')).toHaveLength(3);
    expect(made('$randomEmail')).toMatch(/^user-[a-z0-9]{10}@example\.com$/);
  });
});

// Trying values: which values a form means, and which results stand out.

import type { TryPlace, UserText } from './types';

/** How many values one run tries at most, as the backend checks. */
export const MAX_VALUES = 1000;

/** Fewer results of a kind say nothing about what is usual. */
const ENOUGH = 5;
/** Sizes this close (bytes, share of the usual one) are the same: a value may be repeated. */
const SAME_BYTES = 16;
const SAME_SHARE = 0.05;
/** How many usual deviations away stands out. */
const DEVIATIONS = 5;
/** Slower than usual by this factor and at least by this many milliseconds stands out. */
const SLOW_FACTOR = 3;
const SLOW_MS = 200;

export interface ValuesForm {
  kind: 'list' | 'range';
  /** One value per line. */
  list: string;
  from: string;
  to: string;
  step: string;
}

/** What the results of one value are compared by. */
export interface Measured {
  /** `null` without a response. */
  status: number | null;
  sizeBytes: number;
  elapsedMs: number;
}

/** What is unusual about a result. */
export interface Outlier {
  status: boolean;
  size: boolean;
  time: boolean;
}

/** Values are lines of a list, or numbers up to and including `to`. */
export function valuesOf(form: ValuesForm): string[] | UserText {
  const values = form.kind === 'list' ? listed(form.list) : numbers(form);
  if (!Array.isArray(values)) return values;
  if (values.length > 0 && values.length <= MAX_VALUES) return values;
  return { key: 'error.values_to_try', args: { max: String(MAX_VALUES) } };
}

function listed(text: string): string[] {
  return text.split(/\r?\n/).filter((line) => line !== '');
}

function numbers({ from, to, step }: ValuesForm): string[] | UserText {
  const [first, last, by] = [from, to, step || '1'].map(whole);
  if (first === null || last === null || !by || last! < first!) {
    return { key: 'tries.invalid_range', args: {} };
  }
  // `001` to `120` keeps its zeros.
  const digits = from.trim().startsWith('0') ? from.trim().length : 0;
  const values: string[] = [];
  // One more than allowed is enough to see that there are too many.
  for (let value = first!; value <= last! && values.length <= MAX_VALUES; value += by) {
    values.push(String(value).padStart(digits, '0'));
  }
  return values;
}

/** Ids may be longer than a number is exact. */
function whole(text: string): bigint | null {
  const trimmed = text.trim();
  return /^\d{1,30}$/.test(trimmed) ? BigInt(trimmed) : null;
}

/** Tells places apart, e.g. as value of a select. */
export function placeKey(place: TryPlace): string {
  return JSON.stringify(place);
}

/**
 * What stands out in each of `results`: another status than most, a size
 * unlike others with the same status, or far slower than usual.
 */
export function outliers(results: readonly Measured[]): Outlier[] {
  if (results.length < ENOUGH) {
    return results.map(() => ({ status: false, size: false, time: false }));
  }
  const byStatus = new Map<number | null, number[]>();
  for (const { status, sizeBytes } of results) {
    const sizes = byStatus.get(status) ?? [];
    byStatus.set(status, [...sizes, sizeBytes]);
  }
  const counts = [...byStatus.values()].map((sizes) => sizes.length);
  const most = Math.max(...counts);
  const usual = new Map([...byStatus].map(([status, sizes]) => [status, usualSize(sizes)]));
  const time = median(results.map(({ elapsedMs }) => elapsedMs));
  return results.map(({ status, sizeBytes, elapsedMs }) => ({
    status: byStatus.get(status)!.length < most,
    size: status !== null && !usual.get(status)!(sizeBytes),
    time: elapsedMs > time * SLOW_FACTOR && elapsedMs > time + SLOW_MS,
  }));
}

/** Tells whether a size is like the others. */
function usualSize(sizes: number[]): (size: number) => boolean {
  if (sizes.length < ENOUGH) return () => true;
  const middle = median(sizes);
  const deviation = median(sizes.map((size) => Math.abs(size - middle)));
  const allowed = Math.max(deviation * DEVIATIONS, middle * SAME_SHARE, SAME_BYTES);
  return (size) => Math.abs(size - middle) <= allowed;
}

function median(values: readonly number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)]!;
}

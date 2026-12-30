// Comparing two responses: headers and body. The order of the fields in a
// JSON object means nothing, so it is no difference.

import { diffLines, type DiffLine } from './diff';
import type { BodyView, HeaderView, ResponseView } from './types';

/** Something a response can be compared with. */
export interface Comparable {
  id: string;
  /** For the list to choose from, in the user's language. */
  label: string;
  response: ResponseView;
  /** Whether its time is known (examples are not timed). */
  timed: boolean;
}

export interface HeaderChange {
  name: string;
  /** Its values; `null` if it is missing on that side. */
  before: string | null;
  after: string | null;
}

/** The headers that differ, by name; several of one name count as one list. */
export function headerChanges(before: HeaderView[], after: HeaderView[]): HeaderChange[] {
  const valueOf = (headers: HeaderView[], name: string) => {
    const values = headers.filter((header) => header.name.toLowerCase() === name);
    return values.length === 0 ? null : values.map(({ value }) => value).join(', ');
  };
  const names = [...before, ...after].map(({ name }) => name.toLowerCase());
  return [...new Set(names)]
    .sort()
    .map((name) => ({ name, before: valueOf(before, name), after: valueOf(after, name) }))
    .filter((change) => change.before !== change.after);
}

/** The bodies line by line. */
export function bodyChanges(before: BodyView, after: BodyView): DiffLine[] {
  const old = before.pretty && after.pretty ? sortedJson(before.text) : null;
  const now = old === null ? null : sortedJson(after.text);
  return old !== null && now !== null ? diffLines(old, now) : diffLines(before.text, after.text);
}

/**
 * JSON with the fields of every object by name; `null` if reading it would
 * change more than that (e.g. digits of a long number), so no difference is hidden.
 */
function sortedJson(text: string): string | null {
  try {
    const value: unknown = JSON.parse(text);
    if (JSON.stringify(value, null, 2) !== text) return null;
    return JSON.stringify(value, (_, part: unknown) => sorted(part), 2);
  } catch {
    return null;
  }
}

function sorted(value: unknown): unknown {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return value;
  return Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1)));
}

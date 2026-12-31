// Preview of `{{variable}}` placeholders for display. The binding resolution
// happens in Rust when sending (cdog_domain::environment::interpolate); this
// follows the same rules – names trimmed, unclosed `{{` kept, values not
// resolved again, the later enabled row wins – only to show what will be sent.

import { dynamicValue } from '../../../../crates/cdog_interchange/src/export/playwright/values';
import type { VariableDraft } from './types';

const PLACEHOLDER = /\{\{([^}]*)\}\}/g;

/** Shown in place of a secret value (the UI never gets the real one). */
export const SECRET_MASK = '••••••';

export interface Preview {
  /** The text with every known placeholder replaced. */
  text: string;
  /** Names without a value, in order of appearance, each once. */
  missing: string[];
}

/** The enabled variables by name (later rows win); secrets masked. */
export function variableValues(variables: readonly VariableDraft[]): Map<string, string> {
  const values = new Map<string, string>();
  for (const variable of variables) {
    if (variable.enabled) {
      values.set(variable.name.trim(), variable.secret ? SECRET_MASK : variable.value);
    }
  }
  return values;
}

/**
 * The values of several variable lists, weakest first (collection,
 * environment, folders outer to inner, request): stronger lists win, as when
 * sending (cdog_domain::scope).
 */
export function scopeValues(layers: readonly (readonly VariableDraft[])[]): Map<string, string> {
  const values = new Map<string, string>();
  for (const layer of layers) {
    for (const [name, value] of variableValues(layer)) values.set(name, value);
  }
  return values;
}

/** Whether `text` contains a placeholder at all. */
export function hasPlaceholders(text: string): boolean {
  return /\{\{[^}]*\}\}/.test(text);
}

/** `text` with placeholders filled from `values`; unknown names are listed. */
export function preview(text: string, values: ReadonlyMap<string, string>): Preview {
  const missing: string[] = [];
  const filled = text.replace(PLACEHOLDER, (placeholder, raw: string) => {
    const name = raw.trim();
    const value = values.get(name);
    if (value !== undefined) return value;
    if (isDynamic(name)) return placeholder;
    if (!missing.includes(name)) missing.push(name);
    return placeholder;
  });
  return { text: filled, missing };
}

// The preview is made by the code the Playwright export uses.
export { dynamicValue };

/** Where a variable's value comes from (the strongest place that has it). */
export type VariableSource = 'dynamic' | 'collection' | 'environment' | 'folder' | 'request';

/**
 * Values made anew for every request (cdog_domain::dynamic); variables of the
 * same name win. These are described by what they are …
 */
const RANDOM_VALUES = ['$uuid', '$randomInt', '$randomString', '$randomEmail'];
/** … and these, which show what can be written, by what they give now. */
const MOMENTS = [
  '$now',
  '$now +1h',
  '$now -1d',
  '$now utc',
  '$now iso',
  '$now Europe/Berlin',
  "$now 'dd.MM.yyyy HH:mm'",
  '$today',
  '$today +1d',
  '$timestamp',
  '$timestampMs',
  '$isoTimestamp',
];

const isDynamic = (name: string) => dynamicValue(name) !== undefined;

/** A variable as the editor suggests and explains it. */
export interface VariableInfo {
  /** The value; secrets masked. */
  value: string;
  source: VariableSource;
  /** Name of the environment or folder it comes from. */
  where?: string;
}

/** The variables of one place. */
export interface VariableLayer {
  source: VariableSource;
  /** Its name, for environments and folders. */
  where?: string;
  variables: readonly VariableDraft[];
}

/** The variables of several lists with where they come from, weakest first; stronger lists win. */
export function scopeInfo(layers: readonly VariableLayer[]): Map<string, VariableInfo> {
  const info = new Map<string, VariableInfo>();
  for (const { source, where, variables } of layers) {
    for (const [name, value] of variableValues(variables)) {
      if (name !== '') info.set(name, { value, source, ...(where ? { where } : {}) });
    }
  }
  return info;
}

/** `variables` with the dynamic values, described by `describe`; own variables win. */
export function withDynamicValues(
  variables: ReadonlyMap<string, VariableInfo>,
  describe: (name: string) => string,
): Map<string, VariableInfo> {
  const dynamic = [
    ...MOMENTS.map((name) => [name, dynamicValue(name) ?? ''] as const),
    ...RANDOM_VALUES.map((name) => [name, describe(name)] as const),
  ].map(([name, value]): [string, VariableInfo] => [name, { value, source: 'dynamic' }]);
  return new Map([...dynamic, ...variables]);
}

/** An unfinished `{{name` right before the caret: where the name starts and what is typed of it. */
export interface Suggestion {
  start: number;
  typed: string;
}

/** The `{{…` being typed at `caret`, or `null` if the caret is not inside an open placeholder. */
export function suggestionAt(text: string, caret: number): Suggestion | null {
  const before = text.slice(0, caret);
  const open = before.lastIndexOf('{{');
  if (open < 0) return null;
  const typed = before.slice(open + 2);
  if (/[{}]/.test(typed)) return null;
  return { start: open + 2, typed: typed.trimStart() };
}

/** Names of `variables` that fit what is typed: starting with it first, then containing it. */
export function suggestionsFor(
  variables: ReadonlyMap<string, VariableInfo>,
  typed: string,
): string[] {
  const wanted = typed.toLowerCase();
  // Dynamic values after the user's own variables.
  const last = (name: string) => Number(variables.get(name)?.source === 'dynamic');
  const names = [...variables.keys()].sort((a, b) => last(a) - last(b) || a.localeCompare(b));
  const starting = names.filter((name) => name.toLowerCase().startsWith(wanted));
  const containing = names.filter(
    (name) => !starting.includes(name) && name.toLowerCase().includes(wanted),
  );
  return [...starting, ...containing];
}

/** `text` with the placeholder at `suggestion` completed to `{{name}}`; the caret goes after it. */
export function complete(
  text: string,
  caret: number,
  suggestion: Suggestion,
  name: string,
): { text: string; caret: number } {
  const after = text.slice(caret);
  const closing = after.startsWith('}}') ? 2 : 0;
  const completed = `${text.slice(0, suggestion.start)}${name}}}`;
  return { text: completed + after.slice(closing), caret: completed.length };
}

/** The placeholders in `text` with what they are: known variables with value and source, or unknown. */
export function placeholdersIn(
  text: string,
  variables: ReadonlyMap<string, VariableInfo>,
): { name: string; info: VariableInfo | null }[] {
  const found: { name: string; info: VariableInfo | null }[] = [];
  for (const match of text.matchAll(PLACEHOLDER)) {
    const name = match[1]!.trim();
    if (found.some((entry) => entry.name === name)) continue;
    found.push({ name, info: infoOf(name, variables) });
  }
  return found;
}

/** What `{{name}}` stands for: a variable, else a built-in value. */
function infoOf(name: string, variables: ReadonlyMap<string, VariableInfo>): VariableInfo | null {
  const own = variables.get(name);
  if (own) return own;
  const value = dynamicValue(name);
  return value === undefined ? null : { value, source: 'dynamic' };
}

/** The placeholder of `text` around `position`, and where it is. */
export function placeholderAt(
  text: string,
  position: number,
  variables: ReadonlyMap<string, VariableInfo>,
): { name: string; info: VariableInfo | null; from: number; to: number } | null {
  for (const match of text.matchAll(PLACEHOLDER)) {
    const from = match.index;
    const to = from + match[0].length;
    if (from > position) return null;
    if (position > to) continue;
    const name = match[1]!.trim();
    return { name, info: infoOf(name, variables), from, to };
  }
  return null;
}

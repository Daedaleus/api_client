// Variables in words, for popups and suggestions.

import { i18n } from './i18n/i18n.svelte';
import { type VariableInfo, withDynamicValues } from './variables';

/** Where a value comes from, e.g. `environment “Dev”`. */
export function describeSource({ source, where }: VariableInfo): string {
  const kind = i18n.t(`variables.source_${source}`);
  return where ? i18n.t('variables.source_named', { kind, name: where }) : kind;
}

/** Name, value and where it comes from – or that nobody knows it. */
export function describeVariable(
  name: string,
  info: VariableInfo | null,
): [name: string, value: string, source: string] {
  if (!info) return [name, i18n.t('variables.unknown'), i18n.t('variables.unknown_hint')];
  return [name, info.value || i18n.t('variables.empty_value'), describeSource(info)];
}

/** `variables` with the built-in values. */
export function withBuiltIn(variables: ReadonlyMap<string, VariableInfo>) {
  return withDynamicValues(variables, (name) => i18n.t(`variables.dynamic_${name.slice(1)}`));
}

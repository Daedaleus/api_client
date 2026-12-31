// What the fields of a request or page know about `{{variables}}`: set once
// by the editor around them, so it need not be passed through every part.

import { getContext, setContext } from 'svelte';

import type { VariableInfo } from './variables';

export interface VariableHelp {
  /** The variables that apply, with value and where it comes from. */
  readonly variables: ReadonlyMap<string, VariableInfo>;
}

const KEY = Symbol('variables');
const NONE: VariableHelp = { variables: new Map() };

/** Gives the fields inside this component `help` (with getters, so it stays current). */
export function provideVariables(help: VariableHelp): void {
  setContext(KEY, help);
}

/** What the component around has provided; nothing known without one. */
export function useVariables(): VariableHelp {
  return getContext<VariableHelp | undefined>(KEY) ?? NONE;
}

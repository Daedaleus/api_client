// Environments below other environments (as in cdog_domain::environment_tree):
// a stage with one environment per role. The inner one has the variables of
// the outer ones and overrides them. A missing parent or a circle, possible
// in files edited by hand, ends the chain.

import type { EnvironmentColor, EnvironmentDraft } from './types';

/** Between the names in a path; the command line takes it with or without spaces. */
const SEPARATOR = ' / ';

export interface EnvironmentNode {
  environment: EnvironmentDraft;
  /** The names from the outermost environment on, e.g. `DEV / Customer`. */
  path: string;
}

/** The environment `id` with everything it belongs to, outermost (weakest) first. */
export function environmentLayers(
  environments: readonly EnvironmentDraft[],
  id: string | null,
): EnvironmentDraft[] {
  const chain: EnvironmentDraft[] = [];
  let next = id;
  while (next !== null) {
    const environment = environments.find((candidate) => candidate.id === next);
    if (!environment || chain.includes(environment)) break;
    chain.unshift(environment);
    next = environment.parentId ?? null;
  }
  return chain;
}

export function environmentPath(environments: readonly EnvironmentDraft[], id: string): string {
  return environmentLayers(environments, id)
    .map(({ name }) => name)
    .join(SEPARATOR);
}

/** The colour that marks `id`: its own, else that of the closest environment around it. */
export function environmentColor(
  environments: readonly EnvironmentDraft[],
  id: string | null,
): EnvironmentColor | null {
  const colors = environmentLayers(environments, id).map(({ color }) => color ?? null);
  return colors.filter((color) => color !== null).at(-1) ?? null;
}

/** All environments, each followed by those that belong to it. */
export function environmentTree(environments: readonly EnvironmentDraft[]): EnvironmentNode[] {
  const nodes: EnvironmentNode[] = [];
  const add = (environment: EnvironmentDraft) => {
    if (nodes.some((node) => node.environment === environment)) return;
    nodes.push({ environment, path: environmentPath(environments, environment.id) });
    environments.filter(({ parentId }) => parentId === environment.id).forEach(add);
  };
  environments.filter(({ id }) => environmentLayers(environments, id).length === 1).forEach(add);
  // Those in a circle have no outermost one.
  environments.forEach(add);
  return nodes;
}

/** What `id` can belong to: everything but itself and what belongs to it. */
export function possibleParents(
  environments: readonly EnvironmentDraft[],
  id: string,
): EnvironmentNode[] {
  return environmentTree(environments).filter(({ environment }) =>
    environmentLayers(environments, environment.id).every((layer) => layer.id !== id),
  );
}

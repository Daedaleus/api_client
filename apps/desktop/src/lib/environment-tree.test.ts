import { describe, expect, it } from 'vitest';

import {
  environmentColor,
  environmentLayers,
  environmentPath,
  environmentTree,
  possibleParents,
} from './environment-tree';
import type { EnvironmentColor, EnvironmentDraft } from './types';

function environment(
  id: string,
  parentId: string | null = null,
  color: EnvironmentColor | null = null,
): EnvironmentDraft {
  return { id, name: id.toUpperCase(), parentId, color, variables: [], readOnly: false };
}

const STAGES = [
  environment('user', 'dev'),
  environment('int'),
  environment('dev', null, 'green'),
  environment('admin', 'user', 'red'),
];

describe('environments below others', () => {
  it('are layered from the outermost one on', () => {
    expect(environmentLayers(STAGES, 'admin').map(({ id }) => id)).toEqual([
      'dev',
      'user',
      'admin',
    ]);
    expect(environmentPath(STAGES, 'user')).toBe('DEV / USER');
    expect(environmentLayers(STAGES, null)).toEqual([]);
    expect(environmentLayers(STAGES, 'gone')).toEqual([]);
  });

  it('are listed after what they belong to', () => {
    expect(environmentTree(STAGES).map(({ path }) => path)).toEqual([
      'INT',
      'DEV',
      'DEV / USER',
      'DEV / USER / ADMIN',
    ]);
  });

  it('take over the colour', () => {
    expect(environmentColor(STAGES, 'user')).toBe('green');
    expect(environmentColor(STAGES, 'admin')).toBe('red');
    expect(environmentColor(STAGES, 'int')).toBeNull();
  });

  it('cannot belong to themselves or their own', () => {
    const ids = possibleParents(STAGES, 'user').map((node) => node.environment.id);
    expect(ids).toEqual(['int', 'dev']);
  });

  it('survive circles and missing parents', () => {
    const odd = [environment('a', 'b'), environment('b', 'a'), environment('c', 'gone')];
    expect(environmentTree(odd).map(({ path }) => path)).toEqual(['C', 'B / A', 'A / B']);
  });
});

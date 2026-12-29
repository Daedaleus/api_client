import { ensureSyntaxTree } from '@codemirror/language';
import { EditorState } from '@codemirror/state';
import { describe, expect, it } from 'vitest';

import { graphql } from './graphql-language';

/** The coloured parts of `doc`, as `kind:text`. */
function tokens(doc: string): string[] {
  const state = EditorState.create({ doc, extensions: graphql() });
  const found: string[] = [];
  ensureSyntaxTree(state, doc.length, 5000)?.iterate({
    enter: ({ name, from, to, node }) => {
      if (!node.firstChild && name !== 'Document') found.push(`${name}:${doc.slice(from, to)}`);
    },
  });
  return found;
}

describe('graphql', () => {
  it('tells keywords, variables, values and comments apart', () => {
    const found = tokens('query Tea($id: ID!) { tea(id: $id, n: -1.5, ok: true) } # done');
    expect(found).toContain('keyword:query');
    expect(found).toContain('propertyName:$id');
    expect(found).toContain('number:-1.5');
    expect(found).toContain('bool:true');
    expect(found).toContain('comment:# done');
    expect(found.join()).not.toContain('Tea');
  });

  it('follows strings, also over several lines', () => {
    const found = tokens('{ a(x: "q\\"r") }\n"""\nquery\n""" type');
    expect(found).toContain('string:"q\\"r"');
    expect(found).toContain('keyword:type');
    expect(found).not.toContain('keyword:query');
  });
});

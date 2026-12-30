// Suggestions inside the strings of a script that name something of the
// collection: requests in `send('…')`, variables in `env.get('…')`, and what
// the last XML response has in `find('…')`. The TypeScript checker knows the
// API, but not what the collection contains.

import type { Completion, CompletionContext, CompletionResult } from '@codemirror/autocomplete';

import { xmlNames } from './xml-text';

/** A request as `send` names it. */
export interface RequestName {
  /** Folders and request, e.g. `Auth/Login`. */
  path: string;
  method: string;
}

/** What scripts can name. */
export interface ScriptNames {
  /** The requests `send` can send; none outside flows. */
  requests: readonly RequestName[];
  variables: readonly string[];
  /** XML responses whose elements it can ask for. */
  xml?: readonly string[];
}

/** The calls whose first argument is a name, before the cursor. */
const CALL = String.raw`(?:(?:^|[^\w$.])(send|env\s*\.\s*(?:get|has|set))|\.\s*(find|findAll|attribute))\s*\(\s*`;
/** … with the string begun: its quote and what is typed of it. */
const IN_STRING = new RegExp(CALL + String.raw`(['"\`])((?:\\.|(?!\3)[^\\])*)$`);
/** … with nothing typed yet. */
const AT_ARGUMENT = new RegExp(CALL + '$');
/** Lists have a `find`, too: without a string it must follow `res.xml()`. */
const OF_XML = /\.\s*xml\s*\(\s*\)\s*\??\s*$/;
/** The names are short; no need to look further back. */
const LOOK_BACK = 500;

/**
 * Names at the cursor, or `null` if it is not in the first argument of one of
 * the calls. Replaces the whole string, so a name can be changed, too.
 */
export function completeName(
  names: ScriptNames,
  context: CompletionContext,
): CompletionResult | null {
  const line = context.state.doc.lineAt(context.pos);
  const before = context.state.sliceDoc(Math.max(line.from, context.pos - LOOK_BACK), context.pos);
  const inString = IN_STRING.exec(before);
  if (inString) {
    const [, named, asked, quote = "'", typed = ''] = inString;
    const rest = context.state.sliceDoc(context.pos, line.to);
    return {
      from: context.pos - typed.length,
      to: context.pos + restOfName(rest, quote),
      options: options(names, named ?? asked, (name) => escaped(name, quote)),
      // While typing on in the same string; not if the text around it was replaced.
      validFor: (text, from, _to, state) =>
        !/['"`\\]/.test(text) && state.sliceDoc(from - 1, from) === quote,
    };
  }
  const atArgument = AT_ARGUMENT.exec(before);
  // An argument that is already there is not replaced.
  if (!atArgument || !/^\s*(\)|$)/.test(context.state.sliceDoc(context.pos, line.to))) return null;
  const [, named, asked] = atArgument;
  if (asked === 'find' && !OF_XML.test(before.slice(0, atArgument.index))) return null;
  return {
    from: context.pos,
    options: options(names, named ?? asked, (name) => `'${escaped(name, "'")}'`),
  };
}

function options(
  names: ScriptNames,
  call: string | undefined,
  apply: (name: string) => string,
): Completion[] {
  if (call === 'send') {
    return names.requests.map(({ path, method }) => ({
      label: path,
      detail: method,
      type: 'constant',
      apply: apply(path),
    }));
  }
  if (call === 'attribute' || call === 'find' || call === 'findAll') {
    const { paths, attributes } = xmlNames(names.xml ?? []);
    return (call === 'attribute' ? attributes : paths).map(({ name, value }) => ({
      label: name,
      detail: value,
      type: 'property',
      apply: apply(name),
    }));
  }
  return names.variables.map((name) => ({ label: name, type: 'variable', apply: apply(name) }));
}

/**
 * How much of `rest` still belongs to the string: up to its closing quote.
 * Nothing if the string is not closed yet – the next quote is another one's.
 */
function restOfName(rest: string, quote: string): number {
  const end = rest.indexOf(quote);
  return end < 0 || /[(),;]/.test(rest.slice(0, end)) ? 0 : end;
}

/** `name` as it is written between `quote`s. */
function escaped(name: string, quote: string): string {
  const text = name.replaceAll('\\', '\\\\').replaceAll(quote, `\\${quote}`);
  return quote === '`' ? text.replaceAll('${', '\\${') : text;
}

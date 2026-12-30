// What an XML text contains, for the editors: the paths and attributes
// scripts can ask for (see `XmlElement` of the script API), why it is not
// valid, and the names to suggest while it is written.

import type { CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import { completeFromSchema } from '@codemirror/lang-xml';

/** A path or attribute of a document, with a value it has there. */
export interface XmlName {
  name: string;
  value: string;
}

/** What scripts can ask an XML document for. */
export interface XmlNames {
  /** The paths of its elements from the top, e.g. `/Envelope/Body`. */
  paths: XmlName[];
  attributes: XmlName[];
}

/** More are no help in a list. */
const MAX_NAMES = 500;
/** Values are shown up to this length. */
const VALUE_LENGTH = 40;
/** Where browsers say what is wrong: `error on line 2 at column 5: …`. */
const PROBLEM = /line (\d+) at column (\d+): ([^\n]+)/;

function parsed(text: string): { document: Document; problem: string | null } {
  const document = new DOMParser().parseFromString(text, 'text/xml');
  return { document, problem: document.querySelector('parsererror')?.textContent ?? null };
}

/** Each path and attribute of the documents once, in their order. */
export function xmlNames(texts: readonly string[]): XmlNames {
  const paths = new Map<string, string>();
  const attributes = new Map<string, string>();
  const add = (names: Map<string, string>, name: string, value: string) => {
    if (names.size < MAX_NAMES && !names.has(name)) names.set(name, shortened(value));
  };
  for (const text of texts) {
    const { document, problem } = parsed(text);
    if (problem !== null) continue;
    const known = new Map<Element | null, string>([[null, '']]);
    for (const element of document.querySelectorAll('*')) {
      const path = `${known.get(element.parentElement) ?? ''}/${element.localName}`;
      known.set(element, path);
      add(paths, path, element.childElementCount === 0 ? element.textContent : '');
      for (const { prefix, name, localName, value } of element.attributes) {
        if (prefix !== 'xmlns' && name !== 'xmlns') add(attributes, localName, value);
      }
    }
  }
  const listed = (names: Map<string, string>) =>
    [...names].map(([name, value]) => ({ name, value }));
  return { paths: listed(paths), attributes: listed(attributes) };
}

function shortened(value: string): string {
  const text = value.trim().replace(/\s+/g, ' ');
  return text.length > VALUE_LENGTH ? `${text.slice(0, VALUE_LENGTH)}…` : text;
}

/** Why `text` is not valid XML, or `null` if it is (or is empty). */
export function xmlProblem(text: string): string | null {
  if (text.trim() === '') return null;
  const { problem } = parsed(text);
  if (problem === null) return null;
  const [, line, column, message] = PROBLEM.exec(problem) ?? [];
  return message ? `${line}:${column} ${message.trim()}` : problem.trim();
}

/** An opened element's name, as far as it is written out. */
const OPENED = /<([\p{L}_][\p{L}\p{N}_.:-]*)/gu;

/**
 * Suggestions while XML is written: the elements the text has already, and
 * the end tag that is due.
 */
export function completeXml(context: CompletionContext): CompletionResult | null {
  const names = new Set<string>();
  for (const { index, 0: tag, 1: name } of context.state.doc.toString().matchAll(OPENED)) {
    // Not the one being typed.
    const isTyped = index < context.pos && context.pos <= index + tag.length;
    if (name !== undefined && !isTyped) names.add(name);
  }
  const elements = [...names].map((name) => ({ name }));
  return completeFromSchema(elements, [])(context) as CompletionResult | null;
}

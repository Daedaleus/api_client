// The value at a place in XML text and how scripts reach it, like
// `json-value.ts` for JSON. Names are without namespace prefix, as in the
// script API (`XmlElement`).

import { quoted, type PickedValue } from './json-value';

const TOKEN =
  /<!--[\s\S]*?-->|<!\[CDATA\[[\s\S]*?\]\]>|<\?[\s\S]*?\?>|<\/[^>]*>|<([^\s/>!?]+)((?:"[^"]*"|'[^']*'|[^"'>])*)>/g;
const ATTRIBUTE = /([^\s=/>]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g;

interface OpenElement {
  name: string;
  path: string;
  /** Where its content starts. */
  content: number;
  /** How many elements of each name are in it so far. */
  children: Map<string, number>;
}

function localName(name: string): string {
  return name.slice(name.indexOf(':') + 1);
}

/** Text of XML `source` without elements: entities and CDATA read. */
function decoded(source: string): string {
  const document = new DOMParser().parseFromString(`<a>${source}</a>`, 'text/xml');
  return document.documentElement.textContent;
}

/**
 * The attribute or innermost element of the well-formed XML `text` at
 * `offset`; `null` outside the root element.
 */
export function xmlValueAt(text: string, offset: number): PickedValue | null {
  const open: OpenElement[] = [{ name: '', path: '', content: 0, children: new Map() }];
  for (const token of text.matchAll(TOKEN)) {
    if (token.index > offset) break;
    const end = token.index + token[0].length;
    if (token[0].startsWith('</')) {
      if (offset < end) break;
      open.pop();
      continue;
    }
    const [tag, fullName, attributes = ''] = token;
    const parent = open.at(-1);
    if (fullName === undefined || !parent) continue;
    const name = localName(fullName);
    const position = (parent.children.get(name) ?? 0) + 1;
    parent.children.set(name, position);
    const element: OpenElement = {
      name,
      // Without a position it is the first.
      path: `${parent.path}/${name}${position > 1 ? `[${position}]` : ''}`,
      content: end,
      children: new Map(),
    };
    if (offset < end) {
      const place = offset - token.index - 1 - fullName.length;
      return attributeAt(element, attributes, place) ?? picked(element, text, tag.endsWith('/>'));
    }
    if (!tag.endsWith('/>')) open.push(element);
  }
  const element = open.at(-1);
  return element && open.length > 1 ? picked(element, text, false) : null;
}

function attributeAt(element: OpenElement, text: string, place: number): PickedValue | null {
  for (const match of text.matchAll(ATTRIBUTE)) {
    const [whole, fullName = '', double, single] = match;
    if (place < match.index || place > match.index + whole.length) continue;
    // Declarations of namespaces are no values.
    if (/^xmlns(:|$)/.test(fullName)) return null;
    const name = localName(fullName);
    const source = double ?? single ?? '';
    const actual = `${found(element)}?.attribute(${quoted(name)})`;
    return value(`${element.path}/@${name}`, name, source, actual);
  }
  return null;
}

function picked(element: OpenElement, text: string, isEmpty: boolean): PickedValue {
  const source = isEmpty ? '' : textOnly(text, element.content);
  if (source !== null) {
    return value(element.path, element.name, source, `${found(element)}?.text`);
  }
  // Of an element with others in it only that it is there.
  const check = `expect(${found(element)}).toBeDefined();`;
  return {
    path: element.path,
    source: `<${element.name}>`,
    test: `test(${quoted(element.path)}, () => {\n  ${check}\n});`,
    variable: `env.set(${quoted(element.name)}, ${found(element)}?.text ?? '');`,
  };
}

/** The content starting at `start` if there are no elements in it. */
function textOnly(text: string, start: number): string | null {
  const rest = text.slice(start);
  for (const token of rest.matchAll(TOKEN)) {
    if (token[0].startsWith('</')) return rest.slice(0, token.index);
    if (token[1] !== undefined) return null;
  }
  return null;
}

function found(element: OpenElement): string {
  return `res.xml().find(${quoted(element.path)})`;
}

function value(path: string, name: string, source: string, actual: string): PickedValue {
  return {
    path,
    source,
    test: `test(${quoted(path)}, () => {\n  expect(${actual}).toBe(${quoted(decoded(source))});\n});`,
    variable: `env.set(${quoted(name)}, ${actual} ?? '');`,
  };
}

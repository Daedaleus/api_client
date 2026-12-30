// What someone pasted into the input of the start page: a request, a cURL
// command or a link to an API description.

import { METHODS } from './http';

export type QuickStart =
  | { kind: 'curl'; text: string }
  /** Probably an API description or an exported collection to import. */
  | { kind: 'description'; url: string }
  | { kind: 'request'; method: string; url: string };

const CURL = /^(?:\$\s*)?(curl(?:\.exe)?\s[\s\S]*)$/i;
const WITH_METHOD = new RegExp(`^(${METHODS.join('|')})\\s+(\\S.*)$`, 'i');
/** Paths that usually lead to a description: by name, or a YAML file. */
const DESCRIPTION = /openapi|swagger|api-docs|postman_collection|\.ya?ml$/i;

/** Whether `text` can be downloaded as it is. */
export function isWebAddress(text: string): boolean {
  return /^https?:\/\/[^\s{}]+$/i.test(text);
}

/** The path of a web address, without host and query. */
function pathOf(url: string): string {
  return url.replace(/^https?:\/\/[^/?#]*/i, '').replace(/[?#].*$/, '');
}

/** Reads `input`; `null` if there is nothing in it. */
export function recognise(input: string): QuickStart | null {
  const text = input.trim();
  if (text === '') return null;
  const curl = CURL.exec(text)?.[1];
  if (curl) return { kind: 'curl', text: curl };
  const [, method, address] = WITH_METHOD.exec(text) ?? [];
  if (method && address) return { kind: 'request', method: method.toUpperCase(), url: address };
  // A page that shows a description (Swagger UI) is not the description.
  if (isWebAddress(text) && DESCRIPTION.test(pathOf(text)) && !/\.html?$/i.test(pathOf(text))) {
    return { kind: 'description', url: text };
  }
  return { kind: 'request', method: 'GET', url: text };
}

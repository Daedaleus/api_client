// Which syntax colours a text gets, from its `Content-Type` or – without a
// known one – from how it starts.

import { css } from '@codemirror/lang-css';
import { html } from '@codemirror/lang-html';
import { javascript } from '@codemirror/lang-javascript';
import { json } from '@codemirror/lang-json';
import { xml } from '@codemirror/lang-xml';
import type { Extension } from '@codemirror/state';

import { graphql } from './graphql-language';

export type CodeLanguage = 'json' | 'xml' | 'html' | 'javascript' | 'css' | 'graphql' | 'plain';

const SUPPORT: Record<CodeLanguage, () => Extension> = {
  json,
  xml,
  html,
  javascript,
  css,
  graphql,
  plain: () => [],
};

/** Media types (without parameters) by language; the first match counts. */
const MEDIA_TYPES: readonly [RegExp, CodeLanguage][] = [
  [/[/+]json$/, 'json'],
  [/^text\/html$|^application\/xhtml\+xml$/, 'html'],
  [/[/+]xml$/, 'xml'],
  [/[/](x-)?(java|ecma)script$/, 'javascript'],
  [/^text\/css$/, 'css'],
];

/** CodeMirror's parser for `language`. */
export function languageSupport(language: CodeLanguage): Extension {
  return SUPPORT[language]();
}

/** The language of `text`, by content type or else by how it starts. */
export function languageOf(text: string, contentType = ''): CodeLanguage {
  const mediaType = (contentType.split(';')[0] ?? '').trim().toLowerCase();
  const known = MEDIA_TYPES.find(([pattern]) => pattern.test(mediaType));
  if (known) return known[1];
  const start = text.slice(0, 200).trimStart();
  if (/^<(!doctype html|html)\b/i.test(start)) return 'html';
  if (/^<[?!a-z]/i.test(start)) return 'xml';
  return /^[[{]\s*(["[{\]}\d-]|true|false|null)/.test(start) && !start.startsWith('{{')
    ? 'json'
    : 'plain';
}

// Syntax colours for GraphQL. A tokenizer is enough for that; a full parser
// with completion would need the server's schema and the graphql package.

import { LanguageSupport, StreamLanguage, type StreamParser } from '@codemirror/language';

const KEYWORDS =
  /^(query|mutation|subscription|fragment|on|schema|scalar|type|interface|union|enum|input|directive|extend|implements|repeatable)\b/;
const LITERALS = /^(true|false|null)\b/;
const NAME = /^[_A-Za-z]\w*/;

interface State {
  /** Inside a block string (`"""`), which may span lines. */
  block: boolean;
}

const parser: StreamParser<State> = {
  name: 'graphql',
  startState: () => ({ block: false }),
  token(stream, state) {
    if (state.block) {
      state.block = !stream.match(/^.*?"""/);
      if (state.block) stream.skipToEnd();
      return 'string';
    }
    if (stream.eatSpace()) return null;
    if (stream.match('"""')) {
      state.block = true;
      return 'string';
    }
    if (stream.match(/^"(?:[^"\\]|\\.)*"?/)) return 'string';
    if (stream.match(/^#.*/)) return 'comment';
    if (stream.match(/^-?\d+(\.\d+)?([eE][+-]?\d+)?/)) return 'number';
    if (stream.match(/^[$@][_A-Za-z]\w*/)) return 'propertyName';
    if (stream.match(KEYWORDS)) return 'keyword';
    if (stream.match(LITERALS)) return 'bool';
    if (stream.match(NAME)) return null;
    stream.next();
    return 'punctuation';
  },
  languageData: {
    commentTokens: { line: '#' },
    closeBrackets: { brackets: ['(', '[', '{', '"'] },
  },
};

/** CodeMirror support for GraphQL documents. */
export function graphql(): LanguageSupport {
  return new LanguageSupport(StreamLanguage.define(parser));
}

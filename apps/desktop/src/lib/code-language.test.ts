import { EditorState } from '@codemirror/state';
import { language } from '@codemirror/language';
import { describe, expect, it } from 'vitest';

import { languageOf, languageSupport } from './code-language';

describe('languageOf', () => {
  it.each([
    ['application/json; charset=utf-8', 'json'],
    ['application/problem+json', 'json'],
    ['text/html', 'html'],
    ['application/xhtml+xml', 'html'],
    ['application/xml', 'xml'],
    ['image/svg+xml', 'xml'],
    ['Text/JavaScript', 'javascript'],
    ['application/x-javascript', 'javascript'],
    ['text/css', 'css'],
  ])('knows %s', (contentType, expected) => {
    expect(languageOf('', contentType)).toBe(expected);
  });

  it.each([
    ['  {"a": 1}', 'json'],
    ['[]', 'json'],
    ['<!DOCTYPE html><p>', 'html'],
    ['<?xml version="1.0"?>', 'xml'],
    ['<order/>', 'xml'],
    ['{{token}}', 'plain'],
    ['[info] started', 'plain'],
    ['a < b', 'plain'],
    ['', 'plain'],
  ])('guesses %s from its start', (text, expected) => {
    expect(languageOf(text, 'text/plain')).toBe(expected);
  });

  it('has a parser for every language but plain text', () => {
    const parser = (name: Parameters<typeof languageSupport>[0]) =>
      EditorState.create({ extensions: languageSupport(name) }).facet(language)?.name;
    expect(
      ['json', 'xml', 'html', 'javascript', 'css', 'graphql'].map((name) => parser(name as 'json')),
    ).toEqual(['json', 'xml', 'html', 'javascript', 'css', 'graphql']);
    expect(parser('plain')).toBeUndefined();
  });
});

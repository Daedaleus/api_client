import { describe, expect, it } from 'vitest';

import { JsonPathError, queryJson } from './jsonpath';

const shop = {
  limit: 10,
  items: [
    { id: 1, name: 'Green', price: 8.5, tags: ['a'], stock: false, size: { eu: 1 } },
    { id: 2, name: 'Black', price: 12, tags: [], note: null, size: { eu: 2 } },
    { id: 3, name: "Lady's Grey", price: 10, tags: ['b', 'c'], stock: true },
    'loose tea',
  ],
};

/** The ids of the items `filter` accepts. */
const ids = (filter: string) => queryJson(shop, `$.items[?${filter}].id`);

describe('JSONPath filters', () => {
  it('compares with literals, in any order', () => {
    expect(ids('(@.price > 10)')).toEqual([2]);
    expect(ids('@.price >= 10')).toEqual([2, 3]);
    expect(ids('@.price<10')).toEqual([1]);
    expect(ids('10 >= @.price')).toEqual([1, 3]);
    expect(ids('@.price == 1.2e1')).toEqual([2]);
    expect(ids("@.name == 'Green'")).toEqual([1]);
    expect(ids(String.raw`@.name == 'Lady\'s Grey'`)).toEqual([3]);
    expect(ids(String.raw`@["name"] == "\u0047reen"`)).toEqual([1]);
    expect(ids("@.name < 'C'")).toEqual([2]);
    expect(ids('@.stock == true')).toEqual([3]);
    expect(ids('@.note == null')).toEqual([2]);
    expect(ids('@.id != 2')).toEqual([1, 3]);
  });

  it('compares with other places, lists and objects', () => {
    expect(ids('@.price > $.limit')).toEqual([2]);
    expect(ids('@.size == $.items[1].size')).toEqual([2]);
    expect(ids('@.tags == $.items[0].tags')).toEqual([1]);
    expect(ids('@.tags[0] == "b"')).toEqual([3]);
    // Different kinds are neither equal nor ordered; missing equals missing.
    expect(ids("@.price > 'a'")).toEqual([]);
    expect(ids('@.size == @.tags')).toEqual([]);
    expect(ids('@.nope == @.missing')).toEqual([1, 2, 3]);
  });

  it('asks whether something exists', () => {
    expect(ids('(@.stock)')).toEqual([1, 3]);
    expect(ids('@.note')).toEqual([2]);
    expect(ids('!@.stock')).toEqual([2]);
    expect(ids('@.tags[*]')).toEqual([1, 3]);
  });

  it('combines conditions; "and" binds stronger', () => {
    expect(ids('@.id == 1 || @.id == 2 && @.stock')).toEqual([1]);
    expect(ids('(@.id == 1 || @.id == 3) && @.stock == true')).toEqual([3]);
    expect(ids('!(@.id == 1 || @.id == 3)')).toEqual([2]);
  });

  it('knows the functions of the standard', () => {
    expect(ids('length(@.tags) == 2')).toEqual([3]);
    expect(ids('length(@.name) > 5')).toEqual([3]);
    expect(ids('length(@.size) == 1')).toEqual([1, 2]);
    expect(ids('length(@.id) > 0')).toEqual([]);
    expect(ids('count(@.tags[*]) == 0')).toEqual([2]);
    expect(ids('value(@..eu) == 2')).toEqual([2]);
    expect(ids("match(@.name, 'G.*')")).toEqual([1]);
    expect(ids("match(@.name, 'G')")).toEqual([]);
    expect(ids("search(@.name, '[Gg]re')")).toEqual([1, 3]);
    expect(ids("search(@.id, '1')")).toEqual([]);
    expect(ids('search(@.name, @.price)')).toEqual([]);
  });

  it('works on elements and members, nested and next to other selectors', () => {
    expect(queryJson(shop, "$.items[?search(@, 'loose')]")).toEqual(['loose tea']);
    expect(queryJson([1, 5, 9], '$[?@ > 4]')).toEqual([5, 9]);
    expect(queryJson({ a: 1, b: 5 }, '$[?@ > 4]')).toEqual([5]);
    expect(queryJson(shop, '$..[?@.eu].eu')).toEqual([1, 2]);
    expect(ids("@.tags[?@ == 'c']")).toEqual([3]);
    expect(queryJson(shop, "$.items[0, ?match(@.name, 'B.*')].id")).toEqual([1, 2]);
  });

  it('explains filters it cannot use', () => {
    for (const filter of [
      '',
      '@.price >',
      '@.price = 10',
      '(@.price > 10',
      '@.price > 10)',
      '@.id == 1 @.id',
      '10',
      'nope(@.id)',
      'length @.id',
      'length(@.id',
      'length(@.id, 1)',
      'count(1)',
      'match(@.name)',
      "match(@.name, '(')",
      '@.tags[*] == 1',
      '(@.id == 1) == 1',
      '# == 1',
    ]) {
      let thrown: unknown = null;
      try {
        ids(filter);
      } catch (error) {
        thrown = error;
      }
      expect(thrown, filter).toBeInstanceOf(JsonPathError);
    }
  });
});

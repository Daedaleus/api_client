import { describe, expect, it } from 'vitest';

import { bodyFor, searchMethods, withMethod } from './grpc';
import { grpcMethod } from '../test/fake-api';

const get = grpcMethod('Get', '{"id": ""}');
const list = grpcMethod('List', '{}');

describe('searchMethods', () => {
  it('finds methods by words of service and name', () => {
    expect(searchMethods([get, list], '')).toEqual([get, list]);
    expect(searchMethods([get, list], 'orders LI')).toEqual([list]);
    expect(searchMethods([get, list], 'orders/get')).toEqual([get]);
    expect(searchMethods([get, list], 'users')).toEqual([]);
  });
});

describe('withMethod', () => {
  it.each([
    ['grpc://localhost:50051', 'grpc://localhost:50051/shop.Orders/Get'],
    [' grpcs://example.com/a.B/C?x=1 ', 'grpcs://example.com/shop.Orders/Get'],
    ['{{base}}/a.B/C', '{{base}}/shop.Orders/Get'],
    ['grpc://{{host}}:{{port}}/', 'grpc://{{host}}:{{port}}/shop.Orders/Get'],
  ])('completes %s', (url, expected) => {
    expect(withMethod(url, get)).toBe(expected);
  });
});

describe('bodyFor', () => {
  const example = { kind: 'json', content: get.example };

  it('fills an empty body and replaces an untouched example', () => {
    expect(bodyFor({ kind: 'none' }, get, [get, list])).toEqual(example);
    expect(bodyFor({ kind: 'text', content: ' \n' }, get, [get, list])).toEqual(example);
    expect(bodyFor({ kind: 'json', content: list.example }, get, [get, list])).toEqual(example);
  });

  it('keeps what the user has written', () => {
    const own = { kind: 'json', content: '{"id": "7"}' } as const;
    expect(bodyFor(own, get, [get, list])).toBe(own);
    const form = { kind: 'form', fields: [] } as const;
    expect(bodyFor({ ...form, fields: [] }, get, [get])).toEqual(form);
  });
});

import { describe, expect, it } from 'vitest';

import { isWebAddress, recognise } from './quick-start';

describe('recognise', () => {
  it('tells requests, cURL commands and descriptions apart', () => {
    expect(recognise('  \n')).toBeNull();
    expect(recognise(' https://api.example/orders?x=1 ')).toEqual({
      kind: 'request',
      method: 'GET',
      url: 'https://api.example/orders?x=1',
    });
    expect(recognise('post {{baseUrl}}/orders')).toEqual({
      kind: 'request',
      method: 'POST',
      url: '{{baseUrl}}/orders',
    });
    expect(recognise("$ curl -X POST \\\n  'https://x' ")).toEqual({
      kind: 'curl',
      text: "curl -X POST \\\n  'https://x'",
    });
    for (const url of [
      'https://api.example/v3/api-docs?group=shop',
      'https://api.example/openapi.json',
      'http://localhost:8080/swagger/v1/swagger.json',
      'https://files.example/shop.yaml',
      'https://files.example/shop.postman_collection.json',
    ]) {
      expect(recognise(url)).toEqual({ kind: 'description', url });
    }
    for (const url of [
      'https://api.example/data.json',
      'https://swagger.example/orders',
      'https://api.example/swagger-ui/index.html',
      'https://api.example/find?q=openapi',
      '{{baseUrl}}/openapi.json',
      'curling.example/scores',
    ]) {
      expect(recognise(url)?.kind).toBe('request');
    }
  });

  it('knows what can be downloaded', () => {
    expect(isWebAddress('https://x.example/a')).toBe(true);
    expect(isWebAddress('x.example/a')).toBe(false);
    expect(isWebAddress('https://{{host}}/a')).toBe(false);
  });
});

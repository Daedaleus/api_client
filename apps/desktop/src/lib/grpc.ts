// Choosing a gRPC method: finding it in the list and putting it into a request.

import type { GrpcMethod, RequestDraft } from './types';

/** The methods whose service and name contain every word of `query`. */
export function searchMethods(methods: readonly GrpcMethod[], query: string): GrpcMethod[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return methods.filter((method) => {
    const text = `${method.service}/${method.name}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

/** `url` with `method` instead of what follows the server; variables in it stay. */
export function withMethod(url: string, method: GrpcMethod): string {
  const server = /^(?:[a-z]+:\/\/)?[^/?#]*/i.exec(url.trim())?.[0] ?? '';
  return `${server}/${method.service}/${method.name}`;
}

/**
 * The body after choosing `method`: its example, unless the user has written
 * something – an untouched example of another method does not count.
 */
export function bodyFor(
  body: RequestDraft['body'],
  method: GrpcMethod,
  methods: readonly GrpcMethod[],
): RequestDraft['body'] {
  const replaceable =
    body.kind === 'none' ||
    ((body.kind === 'json' || body.kind === 'text') &&
      (body.content.trim() === '' || methods.some((other) => other.example === body.content)));
  return replaceable ? { kind: 'json', content: method.example } : body;
}

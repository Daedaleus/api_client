// The list of a gRPC server's methods, to choose one for a request. It stays
// open next to the request until the user closes it.

import type { Api } from '../api';
import { toUserText } from '../errors';
import { bodyFor, withMethod } from '../grpc';
import type { GrpcMethod, OutgoingRequest, UserText } from '../types';
import type { RequestTab } from './request-tab.svelte';

export class GrpcMethodsState {
  /** The request a method is chosen for, while the list is open. */
  tab = $state.raw<RequestTab | null>(null);
  /** The methods; `null` while the server is asked. */
  methods = $state.raw<GrpcMethod[] | null>(null);
  /** Why there is no list. */
  error = $state.raw<UserText | null>(null);

  readonly #api: Api;
  /** Counts the questions: an answer to an older one is not shown. */
  #asked = 0;

  constructor(api: Api) {
    this.#api = api;
  }

  async open(tab: RequestTab, request: OutgoingRequest): Promise<void> {
    const question = ++this.#asked;
    this.tab = tab;
    this.methods = null;
    this.error = null;
    try {
      const methods = await this.#api.grpcMethods(request);
      if (question === this.#asked) this.methods = methods;
    } catch (error) {
      if (question === this.#asked) this.error = toUserText(error);
    }
  }

  choose(method: GrpcMethod): void {
    if (!this.tab) return;
    const draft = this.tab.draft;
    draft.url = withMethod(draft.url, method);
    draft.body = bodyFor(draft.body, method, this.methods ?? []);
  }

  /** Whether the request calls `method` now. */
  isCurrent(method: GrpcMethod): boolean {
    const url = this.tab?.draft.url ?? '';
    return url === withMethod(url, method);
  }

  close(): void {
    this.#asked++;
    this.tab = null;
  }
}

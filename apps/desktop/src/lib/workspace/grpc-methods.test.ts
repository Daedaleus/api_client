import { describe, expect, it } from 'vitest';

import type { Api } from '../api';
import type { GrpcMethod, OutgoingRequest } from '../types';
import { grpcMethod } from '../../test/fake-api';
import { GrpcMethodsState } from './grpc-methods.svelte';
import type { RequestTab } from './request-tab.svelte';

const tab = () => ({ draft: { url: 'grpc://a', body: { kind: 'none' } } }) as RequestTab;

describe('GrpcMethodsState', () => {
  it('ignores the answer to an older question', async () => {
    const answers: ((methods: GrpcMethod[]) => void)[] = [];
    const api = {
      grpcMethods: () => new Promise<GrpcMethod[]>((resolve) => answers.push(resolve)),
    } as unknown as Api;
    const state = new GrpcMethodsState(api);
    const request = {} as OutgoingRequest;
    const first = state.open(tab(), request);
    state.close();
    const second = state.open(tab(), request);
    answers[0]!([grpcMethod('Old')]);
    await first;
    expect(state.methods).toBeNull();
    answers[1]!([grpcMethod('New')]);
    await second;
    expect(state.methods?.map((method) => method.name)).toEqual(['New']);
  });

  it('chooses nothing while closed', () => {
    const state = new GrpcMethodsState({} as Api);
    state.choose(grpcMethod('Get'));
    expect(state.tab).toBeNull();
  });
});

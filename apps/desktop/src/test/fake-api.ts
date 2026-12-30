// A fake backend for UI tests: records what the UI asks for and answers
// from a queue, or with sensible defaults.

import type { Api, PickOptions, SaveOptions } from '../lib/api';
import type {
  AppEvent,
  AssistRequest,
  AssistResult,
  CollectionView,
  Command,
  CommandAck,
  GrpcMethod,
  Login,
  OutgoingRequest,
  Query,
  QueryResult,
  RequestDraft,
  RunOutcome,
  WebPage,
} from '../lib/types';

/** A queued answer: an acknowledgement, or a failure to reject with. */
export type Answer = CommandAck | { fail: unknown };
export type QueryAnswer = QueryResult | { fail: unknown };

/** A method of the service `shop.Orders`. */
export function grpcMethod(name: string, example = '{}'): GrpcMethod {
  return {
    service: 'shop.Orders',
    name,
    takesStream: false,
    givesStream: false,
    fromServer: false,
    example,
  };
}

export const OK: Extract<RunOutcome, { kind: 'completed' }> = {
  kind: 'completed',
  status: 200,
  reason: 'OK',
  statusClass: 'success',
  elapsedMs: 12,
  sizeBytes: 2,
  headers: [],
  body: { text: 'ok', pretty: false, xml: false, truncated: false, binary: false },
  logs: [],
  scriptError: null,
  tests: [],
  schema: null,
};

/** `Shop` with folder `Auth` (request `Login`) and request `Health`. */
export function shop(): CollectionView {
  return {
    id: 'c1',
    name: 'Shop',
    root: 'C:\\apis\\shop',
    problems: [],
    temporary: false,
    variables: [],
    auth: { kind: 'inherit' },
    certificateCheck: 'inherit',
    transport: { redirects: 'inherit', timeoutSeconds: null, cookies: 'inherit' },
    scripts: { preRequest: '', postResponse: '' },
    docs: '',
    flows: [],
    environments: [
      {
        id: 'e1',
        name: 'Dev',
        parentId: null,
        color: null,
        readOnly: false,
        variables: [
          { name: 'baseUrl', value: 'http://localhost:8080', enabled: true, secret: false },
          { name: 'token', value: '', enabled: true, secret: true },
        ],
      },
    ],
    items: [
      {
        kind: 'folder',
        id: 'f1',
        name: 'Auth',
        readOnly: false,
        variables: [],
        auth: { kind: 'inherit' },
        certificateCheck: 'inherit',
        transport: { redirects: 'inherit', timeoutSeconds: null, cookies: 'inherit' },
        scripts: { preRequest: '', postResponse: '' },
        docs: '',
        items: [
          {
            kind: 'request',
            id: 'r1',
            name: 'Login',
            method: 'POST',
            url: '{{baseUrl}}/auth/login',
            readOnly: false,
          },
        ],
      },
      {
        kind: 'request',
        id: 'r2',
        name: 'Health',
        method: 'GET',
        url: '{{baseUrl}}/health',
        readOnly: false,
      },
    ],
  };
}

export function draft(
  id: string,
  name: string,
  overrides: Partial<RequestDraft> = {},
): RequestDraft {
  return {
    id,
    name,
    method: 'GET',
    url: `https://example.com/${id}`,
    headers: [],
    body: { kind: 'none' },
    variables: [],
    auth: { kind: 'inherit' },
    certificateCheck: 'inherit',
    transport: { redirects: 'inherit', timeoutSeconds: null, cookies: 'inherit' },
    scripts: { preRequest: '', postResponse: '' },
    docs: '',
    pathParams: [],
    disabledQuery: [],
    readOnly: false,
    ...overrides,
  };
}

export function changed(collection: CollectionView, createdId: string | null = null): CommandAck {
  return { type: 'collectionChanged', collection, createdId };
}

export class FakeApi implements Api {
  commands: Command[] = [];
  queries: Query[] = [];
  answers: Answer[] = [];
  queryAnswers: QueryAnswer[] = [];
  handler: ((event: AppEvent) => void) | null = null;
  unsubscribed = false;
  nextRun = 1;
  /** What the folder picker returns. */
  folder: string | null = null;
  /** Emitted before `execute` resolves, to simulate a very fast response. */
  emitBeforeAck: RunOutcome | null = null;

  async execute(command: Command): Promise<CommandAck> {
    this.commands.push(command);
    const answer = this.answers.shift();
    if (answer && 'fail' in answer) throw answer.fail;
    if (answer) return answer;
    if (command.type === 'sendRequest') {
      const runId = this.nextRun++;
      if (this.emitBeforeAck) this.emit(runId, this.emitBeforeAck);
      return { type: 'runStarted', runId };
    }
    throw new Error(`no answer queued for ${command.type}`);
  }

  async query(query: Query): Promise<QueryResult> {
    this.queries.push(query);
    const answer = this.queryAnswers.shift();
    if (answer && 'fail' in answer) throw answer.fail;
    if (answer) return answer;
    if (query.type === 'request') {
      return { type: 'request', request: draft(query.requestId, `Request ${query.requestId}`) };
    }
    throw new Error(`no answer queued for ${query.type}`);
  }

  async onEvent(handler: (event: AppEvent) => void) {
    this.handler = handler;
    return () => {
      this.unsubscribed = true;
    };
  }

  /** URLs imported from; answers come from `answers` like commands. */
  importedUrls: string[] = [];
  /** The login of each of them. */
  importLogins: (Login | null)[] = [];

  async importUrl(url: string, login: Login | null): Promise<CommandAck> {
    this.importedUrls.push(url);
    this.importLogins.push(login);
    const answer = this.answers.shift();
    if (!answer) throw new Error('no answer queued for importUrl');
    if ('fail' in answer) throw answer.fail;
    return answer;
  }

  /** Updates from a URL; answers come from `answers` like commands. */
  updates: { collectionId: string; url: string; login: Login | null }[] = [];

  async checkUpdateFromUrl(
    collectionId: string,
    url: string,
    login: Login | null,
  ): Promise<CommandAck> {
    this.updates.push({ collectionId, url, login });
    const answer = this.answers.shift();
    if (!answer) throw new Error('no answer queued for checkUpdateFromUrl');
    if ('fail' in answer) throw answer.fail;
    return answer;
  }

  /** Answers with gRPC methods; the requests they were asked for in `grpcRequests`. */
  grpcAnswers: (GrpcMethod[] | { fail: unknown })[] = [];
  grpcRequests: OutgoingRequest[] = [];

  async grpcMethods(request: OutgoingRequest): Promise<GrpcMethod[]> {
    this.grpcRequests.push(request);
    const answer = this.grpcAnswers.shift();
    if (!answer) throw new Error('no answer queued for grpcMethods');
    if ('fail' in answer) throw answer.fail;
    return answer;
  }

  /** Answers of the script checker, by request type; checked requests in `assisted`. */
  assistAnswers: (AssistResult | { fail: unknown })[] = [];
  assisted: AssistRequest[] = [];

  async assist(request: AssistRequest): Promise<AssistResult> {
    this.assisted.push(request);
    const answer = this.assistAnswers.shift();
    if (answer && 'fail' in answer) throw answer.fail;
    if (answer) return answer;
    return request.type === 'check'
      ? { type: 'diagnostics', items: [], partial: false }
      : { type: 'completions', items: [] };
  }

  /** The newest version; `null`: this one, an error: cannot be looked up. */
  newestVersion: string | null | { fail: unknown } = null;
  versionChecks = 0;
  /** Pages opened in the browser. */
  opened: WebPage[] = [];

  async appVersion(): Promise<string> {
    return '0.4.0';
  }

  async checkVersion(): Promise<string | null> {
    this.versionChecks++;
    if (this.newestVersion && typeof this.newestVersion === 'object') throw this.newestVersion.fail;
    return this.newestVersion;
  }

  async openPage(page: WebPage): Promise<void> {
    this.opened.push(page);
  }

  /** Asks like the window does when it is closed. */
  close: () => Promise<boolean> = async () => true;

  async onClose(mayClose: () => Promise<boolean>) {
    this.close = mayClose;
    return () => {
      this.close = async () => true;
    };
  }

  /** The options of every file and folder dialog opened. */
  picks: { kind: 'file' | 'folder' | 'save'; options: PickOptions | undefined }[] = [];

  async pickFolder(options?: PickOptions): Promise<string | null> {
    this.picks.push({ kind: 'folder', options });
    return this.folder;
  }

  /** What the file picker returns. */
  file: string | null = null;

  async pickFile(options?: PickOptions): Promise<string | null> {
    this.picks.push({ kind: 'file', options });
    return this.file;
  }

  /** What the save dialog returns. */
  saveFile: string | null = null;

  async pickSaveFile(options?: SaveOptions): Promise<string | null> {
    this.picks.push({ kind: 'save', options });
    return this.saveFile;
  }

  emit(runId: number, outcome: RunOutcome) {
    this.handler?.({ type: 'runFinished', runId, outcome });
  }
}

/** In-memory storage for the remembered collections. */
export function memoryStorage(initial: Record<string, string> = {}) {
  const data = new Map(Object.entries(initial));
  return {
    getItem: (key: string) => data.get(key) ?? null,
    setItem: (key: string, value: string) => void data.set(key, value),
    data,
  };
}

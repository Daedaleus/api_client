import type {
  AppEvent,
  AssistRequest,
  AssistResult,
  Command,
  CommandAck,
  GrpcMethod,
  Login,
  OutgoingRequest,
  Query,
  QueryResult,
  WebPage,
} from './types';

/** Files a file dialog offers: a name and extensions (`*` for all). */
export interface FileFilter {
  name: string;
  extensions: string[];
}

/** Title and filters of a file or folder dialog (texts already translated). */
export interface PickOptions {
  title?: string;
  filters?: FileFilter[];
}

/** A save dialog: like a pick, with a suggested file name. */
export interface SaveOptions extends PickOptions {
  defaultPath?: string;
}

/**
 * Everything the UI needs from the backend and the host. The Tauri
 * implementation lives in `tauri.ts`; tests use a fake. Components never call
 * Tauri directly.
 */
export interface Api {
  /** Carries out a command; rejects with a `UserText` if it cannot. */
  execute(command: Command): Promise<CommandAck>;
  /** Answers a query; rejects with a `UserText` if it cannot. */
  query(query: Query): Promise<QueryResult>;
  /** Calls `handler` for every application event; resolves to an unsubscribe function. */
  onEvent(handler: (event: AppEvent) => void): Promise<() => void>;
  /**
   * Downloads and imports a collection from `url`, signing in with `login`
   * if there is one; rejects with a `UserText` if it cannot
   * (`LOGIN_REQUIRED`: the server asks for a login or did not accept it).
   */
  importUrl(url: string, login: Login | null): Promise<CommandAck>;
  /**
   * Downloads `url` like `importUrl` and compares an open collection with it;
   * nothing is written until the command `applyUpdate`.
   */
  checkUpdateFromUrl(collectionId: string, url: string, login: Login | null): Promise<CommandAck>;
  /** Lists the methods of the gRPC server `request` is for; rejects with a `UserText` if it cannot. */
  grpcMethods(request: OutgoingRequest): Promise<GrpcMethod[]>;
  /** Checks or completes a script for the editor; rejects with a `UserText` if it cannot. */
  assist(request: AssistRequest): Promise<AssistResult>;
  /** This version of the app. */
  appVersion(): Promise<string>;
  /** The newest version if it is newer, else `null`; rejects if it cannot be looked up. */
  checkVersion(): Promise<string | null>;
  /** Opens one of the app's pages in the user's browser. */
  openPage(page: WebPage): Promise<void>;
  /**
   * Calls `mayClose` when the user closes the window, which stays open if it
   * resolves to `false`; resolves to an unsubscribe function.
   */
  onClose(mayClose: () => Promise<boolean>): Promise<() => void>;
  /** Lets the user pick a folder; resolves to its path, or `null` if cancelled. */
  pickFolder(options?: PickOptions): Promise<string | null>;
  /** Lets the user pick a file; resolves to its path, or `null` if cancelled. */
  pickFile(options?: PickOptions): Promise<string | null>;
  /** Lets the user choose where to save a file; resolves to its path, or `null` if cancelled. */
  pickSaveFile(options?: SaveOptions): Promise<string | null>;
}

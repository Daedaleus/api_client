/** Why a JSONPath cannot be used: a translation key and arguments. */
export class JsonPathError extends Error {
  constructor(
    readonly key: string,
    readonly args: Record<string, string> = {},
  ) {
    super(key);
  }
}

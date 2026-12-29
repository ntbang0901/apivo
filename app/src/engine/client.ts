import { fromEngine, sentence, t } from '@/i18n';
import type { Api, ApiError, Envelope, ErrorCode, JsonValue, Nothing } from './api';

/** The line to the engine written in Rust: the Tauri window, or HTTP when running in a browser. */
export interface Transport {
  call(workspace: string | null, method: string, params: unknown): Promise<unknown>;
  /** Returns the function that stops listening. */
  listen(handler: (envelope: Envelope) => void): () => void;
  blobUrl(name: string): string;
}

export class EngineError extends Error {
  readonly code: ErrorCode;
  readonly detail: JsonValue | null;

  constructor({ code, message, detail }: ApiError) {
    super(fromEngine(message));
    this.name = 'EngineError';
    this.code = code;
    this.detail = detail;
  }
}

type Method = keyof Api;
type Params<M extends Method> = Nothing extends Api[M]['params']
  ? [params?: Api[M]['params']]
  : [params: Api[M]['params']];

let transport: Transport | null = null;
let workspace: string | null = null;

export function connect(next: Transport): void {
  transport = next;
}

/** The workspace later calls work with. */
export function enterWorkspace(id: string | null): void {
  workspace = id;
}

/**
 * Tree IDs can repeat between two workspaces, for example created from one template, so caches must include
 * it.
 */
export const currentWorkspace = (): string | null => workspace;

/** Ask again after every await: the user may have moved to another workspace with an item of the same ID. */
export function whileHere(): () => boolean {
  const here = workspace;
  return () => workspace === here;
}

export const call = <M extends Method>(
  method: M,
  ...params: Params<M>
): Promise<Api[M]['result']> => callIn(workspace, method, ...params);

/**
 * Calls in a workspace other than the current one, for example to give back one that finished opening but is
 * no longer needed.
 */
export async function callIn<M extends Method>(
  workspace: string | null,
  method: M,
  ...[params]: Params<M>
): Promise<Api[M]['result']> {
  if (!transport) throw new Error(t("Not connected to the app's engine"));
  return (await transport.call(workspace, method, params ?? {})) as Api[M]['result'];
}

export function listen(handler: (envelope: Envelope) => void): () => void {
  if (!transport) throw new Error(t("Not connected to the app's engine"));
  return transport.listen(handler);
}

/** An address an `<img>` or `<iframe>` can read for content held by the engine. */
export function blobUrl(name: string): string {
  return transport?.blobUrl(name) ?? '';
}

/** The address of a response body, used for images, PDF, audio and the preview page. */
export function responseUrl(id: string): string {
  return blobUrl(`response/${id}`);
}

export function errorMessage(error: unknown): string {
  return sentence(error instanceof Error ? error.message : String(error));
}

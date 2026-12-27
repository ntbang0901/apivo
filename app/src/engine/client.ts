import { sentence, t } from '@/i18n';
import type { Api, ApiError, Envelope, ErrorCode, JsonValue, Nothing } from './api';

/** Đường nối tới phần ruột viết bằng Rust: cửa sổ Tauri, hoặc HTTP khi chạy trong trình duyệt. */
export interface Transport {
  call(workspace: string | null, method: string, params: unknown): Promise<unknown>;
  /** Trả về hàm ngừng nghe. */
  listen(handler: (envelope: Envelope) => void): () => void;
  blobUrl(name: string): string;
}

export class EngineError extends Error {
  readonly code: ErrorCode;
  readonly detail: JsonValue | null;

  constructor({ code, message, detail }: ApiError) {
    super(message);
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

/** Workspace mà các lời gọi sau đó làm việc cùng. */
export function enterWorkspace(id: string | null): void {
  workspace = id;
}

/** ID trong cây có thể trùng giữa hai workspace, ví dụ tạo từ cùng một mẫu, nên bộ nhớ đệm phải kèm nó. */
export const currentWorkspace = (): string | null => workspace;

/** Hỏi lại sau mỗi lần đợi: người dùng có thể đã sang workspace khác, nơi có phần tử cùng ID. */
export function whileHere(): () => boolean {
  const here = workspace;
  return () => workspace === here;
}

export async function call<M extends Method>(
  method: M,
  ...[params]: Params<M>
): Promise<Api[M]['result']> {
  if (!transport) throw new Error(t('Chưa nối với phần ruột của app'));
  return (await transport.call(workspace, method, params ?? {})) as Api[M]['result'];
}

/** Gọi trong một workspace khác với cái đang làm, ví dụ để trả lại một cái mở xong khi không còn cần. */
export async function callIn<M extends Method>(
  workspace: string,
  method: M,
  ...[params]: Params<M>
): Promise<Api[M]['result']> {
  if (!transport) throw new Error(t('Chưa nối với phần ruột của app'));
  return (await transport.call(workspace, method, params ?? {})) as Api[M]['result'];
}

export function listen(handler: (envelope: Envelope) => void): () => void {
  if (!transport) throw new Error(t('Chưa nối với phần ruột của app'));
  return transport.listen(handler);
}

/** Địa chỉ mà thẻ `<img>` hay `<iframe>` đọc được một nội dung phần ruột giữ. */
export function blobUrl(name: string): string {
  return transport?.blobUrl(name) ?? '';
}

/** Địa chỉ của body một response, dùng cho ảnh, PDF, âm thanh và trang xem trước. */
export function responseUrl(id: string): string {
  return blobUrl(`response/${id}`);
}

export function errorMessage(error: unknown): string {
  return sentence(error instanceof Error ? error.message : String(error));
}

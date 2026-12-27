import type { Doc, GrpcDoc, RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { blankBody, blankRequest, blankSettings } from '@/state/blank';

export const blankGrpc = (grpc: Partial<GrpcDoc> = {}): Doc => ({
  kind: 'grpc',
  // Cùng tên mặc định với request HTTP, để nháp chưa đặt tên lấy tên theo địa chỉ.
  name: t('Request mới'),
  description: '',
  tags: [],
  url: '',
  method: '',
  definition: null,
  messages: [],
  metadata: [],
  auth: null,
  options: { deadlineMs: null, serverName: '', showDefaults: false, maxMessageMb: null },
  settings: blankSettings(),
  ...grpc,
});

/** Giữ những gì dùng được cho cả hai: tên, địa chỉ, header, xác thực và body JSON. */
export function grpcFromRequest(request: RequestDoc): Doc {
  const { name, description, tags, url, headers, auth, body, settings } = request;
  const json = body.type === 'json' && body.text.trim() !== '';
  return blankGrpc({
    name,
    description,
    tags,
    url,
    metadata: headers,
    auth,
    settings,
    ...(json && { messages: [{ name: '', text: body.text }] }),
  });
}

export function requestFromGrpc(grpc: GrpcDoc): Doc {
  const { name, description, tags, metadata, auth, messages, settings } = grpc;
  // HTTP không hiểu `grpc://` và `grpcs://`.
  const url = grpc.url.replace(/^grpc(s?):\/\//i, 'http$1://');
  const text = messages[0]?.text ?? '';
  return {
    kind: 'request',
    ...blankRequest({
      name,
      description,
      tags,
      url,
      headers: metadata,
      auth,
      settings,
      ...(text && { method: 'POST', body: { ...blankBody(), type: 'json' as const, text } }),
    }),
  };
}

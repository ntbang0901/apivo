import type { Doc, GrpcDoc, RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { blankBody, blankRequest, blankSettings } from '@/state/blank';

export const blankGrpc = (grpc: Partial<GrpcDoc> = {}): Doc => ({
  kind: 'grpc',
  // The same default name as HTTP requests, so an unnamed draft takes its name from the address.
  name: t('New request'),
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

/** Keeps what works for both: name, address, headers, authorization and JSON body. */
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
  // HTTP does not understand `grpc://` and `grpcs://`.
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

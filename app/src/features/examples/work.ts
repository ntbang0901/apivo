import type { ExampleDoc, ExampleRequest, RequestDoc } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { blankField } from '@/state/blank';
import { docOf, openDoc } from '@/state/docs';
import { isDraft } from '@/state/drafts';
import { examplesIn } from '@/state/examples';
import { showInTree } from '@/state/links';
import { openExample, openNewRequest } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { toast } from '@/ui/toast';
import { addExample, suggestExampleName } from '../parts/examples';
import { attempt } from '../parts/items';

/** Phần của request mà một ví dụ ghi lại. */
export const requestPart = (doc: ExampleRequest): ExampleRequest => ({
  method: doc.method,
  url: doc.url,
  params: doc.params,
  pathParams: doc.pathParams,
  headers: doc.headers,
  body: doc.body,
});

/** Request trong file. Chữ chưa lưu không được theo ví dụ mà vào file trước khi người dùng bấm lưu. */
async function storedRequest(id: string): Promise<RequestDoc | null> {
  const open = docOf(id);
  const doc = isDraft(open) ? open?.doc : (await call('item.read', { id })).doc;
  return doc?.kind === 'request' ? doc : null;
}

/** Tạo ví dụ để viết response bằng tay, khi server chưa có hoặc chưa trả về đúng thứ cần. */
export async function createExample(request: string): Promise<void> {
  const isHere = whileHere();
  const doc = await attempt(t("Couldn't create the example"), () => storedRequest(request));
  if (!doc || !isHere()) return;
  const example: ExampleDoc = {
    id: crypto.randomUUID(),
    name: suggestExampleName(0, '', doc.examples),
    request: requestPart(doc),
    response: {
      status: 200,
      reason: 'OK',
      headers: [blankField({ name: 'Content-Type', value: 'application/json' })],
      body: '',
      base64: false,
      cut: false,
      language: 'json',
    },
    baseline: false,
    rules: { ignored: [], anyOrder: false, key: '', keyOrder: false },
  };
  if (!(await addExample(request, example)) || !isHere()) return;
  showInTree(request, example.id);
  openExample(example.id);
}

/**
 * Mở một request chưa lưu điền sẵn theo ví dụ. Nó nằm cùng chỗ với request gốc nên biến và xác thực vẫn
 * chạy như cũ.
 */
export async function tryExample(request: string, id: string): Promise<void> {
  await openDoc(request);
  const open = docOf(request);
  const example = examplesIn(open).find((one) => one.id === id);
  if (open?.doc.kind !== 'request' || !example) return;
  const { kind: _, savedBodies: __, ...doc } = open.doc;
  const filled = example.request ?? requestPart(doc);
  openNewRequest(
    { ...doc, ...filled, name: [doc.name, example.name].filter(Boolean).join(' – '), examples: [] },
    nodeOf(request)?.parent ?? open.parent,
  );
  if (JSON.stringify(filled).includes('****')) {
    toast(t('This example has secret values that were masked as ****'), {
      kind: 'warn',
      description: t('Fill them in again before sending.'),
    });
  }
}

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

/** The part of the request an example records. */
export const requestPart = (doc: ExampleRequest): ExampleRequest => ({
  method: doc.method,
  url: doc.url,
  params: doc.params,
  pathParams: doc.pathParams,
  headers: doc.headers,
  body: doc.body,
});

/** The request in the file. Unsaved text must not reach the file through an example before the user saves. */
async function storedRequest(id: string): Promise<RequestDoc | null> {
  const open = docOf(id);
  const doc = isDraft(open) ? open?.doc : (await call('item.read', { id })).doc;
  return doc?.kind === 'request' ? doc : null;
}

/**
 * Creates an example to write a response by hand, when the server does not exist or does not yet return what
 * is needed.
 */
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
 * Opens an unsaved request prefilled from the example. It sits where the original does, so variables and
 * authorization work as before.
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

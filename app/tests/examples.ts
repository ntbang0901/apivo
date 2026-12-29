import type { ExampleDoc } from '@/engine/api';

/** A 200 example with a short JSON body. */
export const exampleOf = (id: string, some: Partial<ExampleDoc> = {}): ExampleDoc => ({
  id,
  name: id,
  request: null,
  response: {
    status: 200,
    reason: 'OK',
    headers: [],
    body: '{"a":1}',
    base64: false,
    cut: false,
    language: 'json',
  },
  baseline: false,
  rules: { ignored: [], anyOrder: false, key: '', keyOrder: false },
  ...some,
});

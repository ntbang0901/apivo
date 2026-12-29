import type { Kind } from '@/engine/api';
import { docOf } from '@/state/docs';
import { examplesIn, ownerOf } from '@/state/examples';
import { showSection } from '@/state/sections';
import { openExample } from '@/state/tabs';
import { REQUEST_SECTIONS } from './RequestHalf';
import { RESPONSE_SECTIONS } from './ResponseHalf';

const PLACE = /^\/examples\/(\d+)(?:\/(request|response)\/([^/]+))?/;

export const isInExample = (kind: Kind, pointer: string): boolean =>
  kind === 'request' && PLACE.test(pointer);

const SECTIONS: Record<string, string> = {
  params: 'params',
  pathParams: 'params',
  headers: 'headers',
  body: 'body',
};

/** Opens the example at the section holding the wanted field. */
export function openInExample(
  request: string,
  pointer: string,
  options: { preview: boolean },
): string | null {
  const [, index, half, part = ''] = PLACE.exec(pointer) ?? [];
  const example = examplesIn(docOf(request))[Number(index)];
  if (!example) return null;
  const section = SECTIONS[part];
  if (section)
    showSection(half === 'request' ? REQUEST_SECTIONS : RESPONSE_SECTIONS, example.id, section);
  openExample(example.id, options);
  return ownerOf(example.id);
}

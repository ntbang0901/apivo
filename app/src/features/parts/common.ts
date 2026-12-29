import type { RequestDoc } from '@/engine/api';
import { editDoc, useDocs } from '@/state/docs';

/** The part every item with an address has, whatever its kind. */
export type CommonDoc = Pick<
  RequestDoc,
  'url' | 'params' | 'pathParams' | 'auth' | 'headers' | 'settings' | 'tags' | 'description'
>;

export const useCommon = (id: string): CommonDoc | undefined =>
  useDocs(({ docs }) => docs[id]?.doc as CommonDoc | undefined);

export const editCommon = (
  id: string,
  change: Partial<CommonDoc> | ((doc: CommonDoc) => Partial<CommonDoc>),
): void => editDoc<'request'>(id, change);

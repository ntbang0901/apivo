import type { Kind } from '@/engine/api';
import { t } from '@/i18n';
import { kindTitle } from '@/shell/kinds';
import { isItem } from '@/state/tree';

/** Loại của một phần tử, như người dùng gọi nó. */
export function kindName(kind: Kind): string {
  if (kind === 'collection') return 'Collection';
  if (kind === 'folder') return 'Folder';
  if (kind === 'dataset') return 'Dataset';
  if (kind === 'mock') return 'Mock';
  return isItem(kind) ? kindTitle(kind) : t('Môi trường§một cái');
}

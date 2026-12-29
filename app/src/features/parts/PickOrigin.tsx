import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { follows } from '@/state/linked';
import { nameOf } from '@/state/tree';
import { pickRequest } from './PickRequest';

/** Asks which request becomes the original of `node`. */
export const pickOrigin = (node: TreeNode): Promise<string | undefined> =>
  pickRequest({
    title: t('Choose an original for “{name}”', { name: nameOf(node) }),
    description: t(
      'The parts written here stay as they are. Everything else follows the original.',
    ),
    submitLabel: t('Follow this request'),
    label: t('Original'),
    // Choosing a copy already following this request as its original would make a loop.
    accepts: (one) => !follows(one.id, node.id),
  });

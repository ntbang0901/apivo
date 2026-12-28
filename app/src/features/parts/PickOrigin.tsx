import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { follows } from '@/state/linked';
import { nameOf } from '@/state/tree';
import { pickRequest } from './PickRequest';

/** Hỏi request nào sẽ làm bản gốc của `node`. */
export const pickOrigin = (node: TreeNode): Promise<string | undefined> =>
  pickRequest({
    title: t('Choose an original for “{name}”', { name: nameOf(node) }),
    description: t(
      'The parts written here stay as they are. Everything else follows the original.',
    ),
    submitLabel: t('Follow this request'),
    label: t('Original'),
    // Bản nào đang theo chính request này mà làm gốc của nó thì thành một vòng.
    accepts: (one) => !follows(one.id, node.id),
  });

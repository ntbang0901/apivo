import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { follows } from '@/state/linked';
import { nameOf } from '@/state/tree';
import { pickRequest } from './PickRequest';

/** Hỏi request nào sẽ làm bản gốc của `node`. */
export const pickOrigin = (node: TreeNode): Promise<string | undefined> =>
  pickRequest({
    title: t('Chọn bản gốc cho “{name}”', { name: nameOf(node) }),
    description: t('Phần viết riêng của request này được giữ nguyên, phần còn lại theo bản gốc.'),
    submitLabel: t('Theo request này'),
    label: t('Bản gốc'),
    // Bản nào đang theo chính request này mà làm gốc của nó thì thành một vòng.
    accepts: (one) => !follows(one.id, node.id),
  });

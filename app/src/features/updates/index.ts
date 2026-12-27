import { CircleArrowUp } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { english } from './english';
import { askForUpdate } from './open';
import { canUpdate } from './state';
import { UpdateStatus, UpdateWatch } from './UpdateStatus';

export const updates: Feature = {
  id: 'updates',
  english,
  hosts: [{ id: 'updates', order: 90, component: UpdateWatch }],
  commands: [
    {
      id: 'app.update',
      title: () => t('Tìm bản cập nhật…'),
      icon: CircleArrowUp,
      anywhere: true,
      menu: ['app', 90],
      enabled: canUpdate,
      run: askForUpdate,
    },
  ],
  status: [
    {
      id: 'update',
      side: 'right',
      order: 5,
      title: () => t('Cập nhật app'),
      component: UpdateStatus,
    },
  ],
};

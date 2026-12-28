import { CircleArrowUp } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { askForUpdate } from './open';
import { canUpdate } from './state';
import { UpdateButton, UpdateWatch } from './UpdateButton';
import { vietnamese } from './vietnamese';

export const updates: Feature = {
  id: 'updates',
  vietnamese,
  hosts: [{ id: 'updates', order: 90, component: UpdateWatch }],
  commands: [
    {
      id: 'app.update',
      title: () => t('Check for updates…'),
      icon: CircleArrowUp,
      anywhere: true,
      menu: ['app', 90],
      enabled: canUpdate,
      run: askForUpdate,
    },
  ],
  title: [{ id: 'update', side: 'right', order: 90, component: UpdateButton }],
};

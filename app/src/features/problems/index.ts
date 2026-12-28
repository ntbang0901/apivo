import { TriangleAlert } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { openProblems, ProblemsStatus } from './ProblemsStatus';
import { ProblemsLabel, ProblemsTab } from './ProblemsTab';
import { watchProblems } from './state';
import { vietnamese } from './vietnamese';

watchProblems();

export const problems: Feature = {
  id: 'problems',
  vietnamese,
  tabs: [
    { type: 'problems', component: ProblemsTab, label: ProblemsLabel, name: () => t('Problems') },
  ],
  status: [
    {
      id: 'problems',
      title: () => t('Problems'),
      side: 'left',
      order: 45,
      component: ProblemsStatus,
    },
  ],
  commands: [
    {
      id: 'problems.open',
      title: () => t('Show workspace problems'),
      icon: TriangleAlert,
      menu: ['view', 335],
      run: openProblems,
    },
  ],
};

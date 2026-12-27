import { Columns3, Globe, Layers, Pencil, Variable } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { openItem } from '@/state/tabs';
import { GLOBALS, useTree } from '@/state/tree';
import { activeEnvironment } from '@/state/variables';
import { addEnvironment, COMPARE, openCompare, useEnvironmentsView } from './actions';
import './careful';
import { CompareLabel, CompareTab } from './compare/CompareTab';
import { EnvironmentEditor } from './EnvironmentEditor';
import { EnvironmentPicker } from './EnvironmentPicker';
import { EnvironmentsView, useEnvironmentMatches } from './EnvironmentsView';
import { english } from './english';
import './follow';
import { VariablesFind } from './VariablesFind';
import { VariablesPanel } from './VariablesPanel';

export const environments: Feature = {
  id: 'environments',
  english,
  sidebar: [
    {
      id: 'environments',
      title: () => t('Môi trường'),
      icon: Layers,
      order: 20,
      place: 'section',
      component: EnvironmentsView,
      useMatches: useEnvironmentMatches,
    },
  ],
  tabs: [
    {
      type: COMPARE,
      component: CompareTab,
      label: CompareLabel,
      name: () => t('So sánh môi trường'),
    },
  ],
  tabTools: [{ id: 'environment', order: 10, component: EnvironmentPicker }],
  sidePanels: [
    {
      id: 'variables',
      title: () => t('Biến'),
      icon: Variable,
      order: 10,
      accepts: (tab) => tab?.type === 'item',
      component: VariablesPanel,
      heading: () => t('Biến của request'),
      tools: VariablesFind,
    },
  ],
  commands: [
    {
      id: 'environment.choose',
      title: () => t('Chọn môi trường'),
      shortcut: 'Mod+E',
      icon: Layers,
      menu: ['request', 300],
      run: () => useEnvironmentsView.setState({ picking: true }),
    },
    {
      id: 'environment.edit',
      title: () => t('Sửa môi trường đang dùng'),
      icon: Pencil,
      enabled: () => activeEnvironment() !== null,
      menu: ['request', 310],
      run: () => {
        const id = activeEnvironment();
        if (id) openItem(id);
      },
    },
    {
      id: 'environment.new',
      title: () => t('Môi trường mới'),
      icon: Layers,
      menu: ['file', 120],
      run: addEnvironment,
    },
    {
      id: 'environment.globals',
      title: () => t('Mở biến toàn cục'),
      icon: Globe,
      menu: ['request', 320],
      run: () => openItem(GLOBALS),
    },
    {
      id: 'environment.compare',
      title: () => t('So sánh các môi trường'),
      icon: Columns3,
      menu: ['request', 330],
      enabled: () => useTree.getState().environments.length > 1,
      run: openCompare,
    },
  ],
  creators: [
    {
      id: 'environment',
      title: () => t('Môi trường§một cái'),
      icon: Layers,
      order: 30,
      command: 'environment.new',
      run: addEnvironment,
    },
  ],
  editors: { environment: EnvironmentEditor },
};

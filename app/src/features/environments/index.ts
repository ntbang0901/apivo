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
import { vietnamese } from './vietnamese';
import './follow';
import { VariablesFind } from './VariablesFind';
import { VariablesPanel } from './VariablesPanel';

export const environments: Feature = {
  id: 'environments',
  vietnamese,
  sidebar: [
    {
      id: 'environments',
      title: () => t('Environments'),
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
      name: () => t('Compare environments'),
    },
  ],
  tabTools: [{ id: 'environment', order: 10, component: EnvironmentPicker }],
  sidePanels: [
    {
      id: 'variables',
      title: () => t('Variables'),
      icon: Variable,
      order: 10,
      accepts: (tab) => tab?.type === 'item',
      component: VariablesPanel,
      heading: () => t('Request variables'),
      tools: VariablesFind,
    },
  ],
  commands: [
    {
      id: 'environment.choose',
      title: () => t('Choose environment'),
      shortcut: 'Mod+E',
      icon: Layers,
      menu: ['request', 300],
      run: () => useEnvironmentsView.setState({ picking: true }),
    },
    {
      id: 'environment.edit',
      title: () => t('Edit the active environment'),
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
      title: () => t('New environment'),
      icon: Layers,
      menu: ['file', 120],
      run: addEnvironment,
    },
    {
      id: 'environment.globals',
      title: () => t('Open global variables'),
      icon: Globe,
      menu: ['request', 320],
      run: () => openItem(GLOBALS),
    },
    {
      id: 'environment.compare',
      title: () => t('Compare environments'),
      icon: Columns3,
      menu: ['request', 330],
      enabled: () => useTree.getState().environments.length > 1,
      run: openCompare,
    },
  ],
  creators: [
    {
      id: 'environment',
      title: () => t('Environment'),
      icon: Layers,
      order: 30,
      command: 'environment.new',
      run: addEnvironment,
    },
  ],
  editors: { environment: EnvironmentEditor },
};

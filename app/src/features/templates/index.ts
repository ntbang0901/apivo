import { LayoutTemplate } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import type { MenuEntry } from '@/ui/Menu';
import { chooseTemplate, saveAsTemplate } from './actions';
import { vietnamese } from './vietnamese';

function templateMenu([node, ...others]: TreeNode[]): MenuEntry[] {
  if (node?.kind !== 'collection' || others.length) return [];
  return [
    {
      label: t('Save this collection as a template…'),
      icon: LayoutTemplate,
      onSelect: () => void saveAsTemplate(node.id),
    },
  ];
}

export const templates: Feature = {
  id: 'templates',
  vietnamese,
  commands: [
    {
      id: 'template.use',
      title: () => t('Create a collection from a template…'),
      icon: LayoutTemplate,
      menu: ['file', 115],
      run: () => chooseTemplate(),
    },
  ],
  creators: [
    {
      id: 'template',
      title: () => t('Collection from template'),
      icon: LayoutTemplate,
      order: 25,
      command: 'template.use',
      run: () => chooseTemplate(),
    },
  ],
  itemMenus: [{ id: 'template', order: 95, entries: templateMenu }],
};

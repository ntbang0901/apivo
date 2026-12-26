import { LayoutTemplate } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import type { MenuEntry } from '@/ui/Menu';
import { chooseTemplate, saveAsTemplate } from './actions';
import { english } from './english';

function templateMenu([node, ...others]: TreeNode[]): MenuEntry[] {
  if (node?.kind !== 'collection' || others.length) return [];
  return [
    {
      label: t('Lưu collection này làm mẫu…'),
      icon: LayoutTemplate,
      onSelect: () => void saveAsTemplate(node.id),
    },
  ];
}

export const templates: Feature = {
  id: 'templates',
  english,
  commands: [
    {
      id: 'template.use',
      title: () => t('Tạo collection từ mẫu…'),
      icon: LayoutTemplate,
      menu: ['file', 115],
      run: () => chooseTemplate(),
    },
  ],
  creators: [
    {
      id: 'template',
      title: () => t('Collection từ mẫu'),
      icon: LayoutTemplate,
      order: 25,
      command: 'template.use',
      run: () => chooseTemplate(),
    },
  ],
  itemMenus: [{ id: 'template', order: 95, entries: templateMenu }],
};

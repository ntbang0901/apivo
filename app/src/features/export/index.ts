import { Archive, Download, PackageOpen } from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import type { MenuEntry } from '@/ui/Menu';
import { english } from './english';
import { openExport, openExportHere } from './open';

function exportMenu(nodes: TreeNode[]): MenuEntry[] {
  if (!nodes.length) return [];
  const items = nodes.map(({ id }) => id);
  return [{ label: t('Xuất…'), icon: Download, onSelect: () => openExport({ items }) }];
}

export const exporting: Feature = {
  id: 'export',
  english,
  commands: [
    {
      id: 'export.open',
      title: () => t('Xuất…'),
      icon: Download,
      menu: ['file', 137],
      run: openExportHere,
    },
    {
      id: 'export.backup',
      title: () => t('Sao lưu cả workspace…'),
      icon: Archive,
      run: () => openExport({ format: 's1post' }),
    },
    {
      id: 'export.dump',
      title: () => t('Xuất data dump cho Postman…'),
      icon: PackageOpen,
      run: () => openExport({ format: 'postman-dump' }),
    },
  ],
  itemMenus: [{ id: 'export', order: 85, entries: exportMenu }],
};

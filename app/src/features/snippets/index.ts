import { CodeXml, SquareTerminal } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { recall } from '@/state/memory';
import { activeItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { copyAsCurl } from './copyCurl';
import { english } from './english';
import { SnippetsPanel } from './SnippetsPanel';

const PANEL = 'snippets';

const isRequest = (id: string): boolean => (docOf(id)?.doc.kind ?? nodeOf(id)?.kind) === 'request';

const activeRequest = (): string | null => {
  const id = activeItem();
  return id && isRequest(id) ? id : null;
};

export const snippets: Feature = {
  id: 'snippets',
  english,
  sidePanels: [
    {
      id: PANEL,
      title: () => t('Mã'),
      icon: CodeXml,
      order: 10,
      accepts: (tab) => tab?.type === 'item' && isRequest(tab.id),
      component: SnippetsPanel,
    },
  ],
  commands: [
    {
      id: 'snippets.show',
      title: () => t('Hiện mã của request'),
      shortcut: 'Mod+Shift+C',
      icon: CodeXml,
      menu: ['request', 210],
      enabled: () => activeRequest() !== null,
      run: () => showArea('sidePanel', recall('sidePanel', null) === PANEL ? null : PANEL),
    },
    {
      id: 'snippets.copyCurl',
      title: () => t('Sao chép thành cURL'),
      icon: SquareTerminal,
      menu: ['request', 220],
      enabled: () => activeRequest() !== null,
      run: () => {
        const id = activeRequest();
        if (id) return copyAsCurl(id);
      },
    },
  ],
  itemMenus: [
    {
      id: 'copyCurl',
      order: 10,
      entries: ([node, ...others]) =>
        node?.kind === 'request' && !others.length
          ? [
              {
                label: t('Sao chép thành cURL'),
                icon: SquareTerminal,
                onSelect: () => void copyAsCurl(node.id),
              },
            ]
          : [],
    },
  ],
};

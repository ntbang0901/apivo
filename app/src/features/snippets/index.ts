import { CodeXml, SquareTerminal } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { recall } from '@/state/memory';
import { activeItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { isCurl } from '../request/curl';
import { openCurlConverter } from './CurlDialog';
import { copyAsCurl } from './copyCurl';
import { english } from './english';
import { SnippetsPanel } from './SnippetsPanel';
import { focusCopy } from './state';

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
      order: 20,
      accepts: (tab) => tab?.type === 'item' && isRequest(tab.id),
      component: SnippetsPanel,
    },
  ],
  commands: [
    {
      id: 'snippets.show',
      title: () => t('Hiện mã của request'),
      shortcut: 'Mod+Alt+C',
      icon: CodeXml,
      menu: ['request', 210],
      enabled: () => activeRequest() !== null,
      run: () => {
        const isOpen = recall('sidePanel', null) === PANEL;
        focusCopy.wanted = !isOpen;
        showArea('sidePanel', isOpen ? null : PANEL);
      },
    },
    {
      id: 'snippets.copyCurl',
      title: () => t('Sao chép thành cURL'),
      shortcut: 'Mod+Shift+C',
      icon: SquareTerminal,
      menu: ['request', 220],
      enabled: () => activeRequest() !== null,
      run: () => {
        const id = activeRequest();
        if (id) return copyAsCurl(id);
      },
    },
    {
      id: 'snippets.convertCurl',
      title: () => t('Đổi lệnh cURL sang mã…'),
      icon: CodeXml,
      menu: ['request', 230],
      run: () => openCurlConverter(),
    },
  ],
  paletteReaders: [
    {
      id: 'curlToCode',
      order: 30,
      // Trả lời cùng lúc với dòng tạo request, không thì dòng này hiện trước và nhận mất phím Enter.
      read: async (text) =>
        isCurl(text)
          ? {
              title: t('Đổi lệnh cURL sang mã'),
              icon: CodeXml,
              action: t('Mở'),
              first: true,
              run: () => openCurlConverter(text),
            }
          : null,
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

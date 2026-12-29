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
import { SnippetsPanel } from './SnippetsPanel';
import { focusCopy } from './state';
import { vietnamese } from './vietnamese';

const PANEL = 'snippets';

const isRequest = (id: string): boolean => (docOf(id)?.doc.kind ?? nodeOf(id)?.kind) === 'request';

const activeRequest = (): string | null => {
  const id = activeItem();
  return id && isRequest(id) ? id : null;
};

export const snippets: Feature = {
  id: 'snippets',
  vietnamese,
  sidePanels: [
    {
      id: PANEL,
      title: () => t('Code'),
      icon: CodeXml,
      order: 20,
      accepts: (tab) => tab?.type === 'item' && isRequest(tab.id),
      component: SnippetsPanel,
    },
  ],
  commands: [
    {
      id: 'snippets.show',
      title: () => t('Show code for the request'),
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
      title: () => t('Copy as cURL'),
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
      title: () => t('Convert a cURL command to code…'),
      icon: CodeXml,
      menu: ['request', 230],
      run: () => openCurlConverter(),
    },
  ],
  paletteReaders: [
    {
      id: 'curlToCode',
      order: 30,
      // Answers together with the create-request row, otherwise that one shows first and takes Enter.
      read: async (text) =>
        isCurl(text)
          ? {
              title: t('Convert a cURL command to code'),
              icon: CodeXml,
              action: t('Open'),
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
                label: t('Copy as cURL'),
                icon: SquareTerminal,
                onSelect: () => void copyAsCurl(node.id),
              },
            ]
          : [],
    },
  ],
};

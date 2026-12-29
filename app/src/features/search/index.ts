import { Replace, ReplaceAll, Search, Undo2 } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { type Feature, runCommand } from '@/shell/registry';
import type { MenuEntry } from '@/ui/Menu';
import { searchPlaces } from './places';
import { canReplace, canUndo, replaceAll, undoReplace } from './replace';
import { SearchView } from './SearchView';
import { askSearch, setNext, useSearch, type Wanted } from './state';
import { vietnamese } from './vietnamese';

function openSearch(change: Partial<Wanted> = {}): void {
  showArea('sidebar', 'search');
  askSearch(change);
}

const LONGEST = 200;

/** Text selected in an editor is usually the text about to be searched for. */
function selected(): string {
  const active = document.activeElement;
  // A one-line input may be a password field being shown, so text is not taken from there.
  if (active instanceof HTMLInputElement) return '';
  const text =
    active instanceof HTMLTextAreaElement
      ? active.value.slice(active.selectionStart, active.selectionEnd)
      : (window.getSelection()?.toString() ?? '');
  return text.includes('\n') || text.length > LONGEST ? '' : text;
}

export const search: Feature = {
  id: 'search',
  vietnamese,
  sidebar: [
    {
      id: 'search',
      title: () => t('Search'),
      icon: Search,
      order: 30,
      place: 'tab',
      component: SearchView,
    },
  ],
  commands: [
    {
      id: 'search.open',
      title: () => t('Search the workspace'),
      shortcut: 'Mod+Shift+F',
      icon: Search,
      menu: ['view', 120],
      run: () => {
        const text = selected();
        openSearch(text ? { text } : {});
      },
    },
    {
      id: 'search.replace',
      title: () => t('Replace in the workspace'),
      shortcut: 'Mod+Shift+H',
      icon: Replace,
      menu: ['view', 121],
      run: () => {
        const text = selected();
        openSearch(text ? { text } : {});
        setNext(useSearch.getState().next ?? '');
      },
    },
    {
      id: 'search.replaceAll',
      title: () => t('Replace every chosen search match'),
      icon: ReplaceAll,
      enabled: canReplace,
      run: () => {
        showArea('sidebar', 'search');
        return replaceAll();
      },
    },
    {
      id: 'search.undo',
      title: () => t('Undo the last replace'),
      icon: Undo2,
      enabled: canUndo,
      run: () => undoReplace(),
    },
  ],
  itemMenus: [
    {
      id: 'search',
      order: 10,
      entries: (nodes): MenuEntry[] => {
        const [node] = nodes;
        if (nodes.length !== 1 || !node) return [];
        if (node.kind !== 'collection' && node.kind !== 'folder') return [];
        return [
          {
            label:
              node.kind === 'collection' ? t('Search this collection') : t('Search this folder'),
            icon: Search,
            onSelect: () => openSearch({ within: node.id }),
          },
        ];
      },
    },
  ],
  tools: [
    {
      id: 'replace',
      order: 20,
      title: () => t('Find and replace'),
      icon: Replace,
      command: 'search.replace',
      run: () => runCommand('search.replace'),
    },
  ],
  paletteFallbacks: [
    {
      id: 'search',
      order: 10,
      icon: Search,
      title: (text) => t('Search the whole workspace for “{text}”', { text }),
      run: (text) => openSearch({ text, within: null }),
    },
  ],
  searchPlaces,
};

import { Search, Undo2 } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import type { MenuEntry } from '@/ui/Menu';
import { english } from './english';
import { searchPlaces } from './places';
import { canUndo, undoReplace } from './replace';
import { SearchView } from './SearchView';
import { askSearch, type Wanted } from './state';

function openSearch(change: Partial<Wanted> = {}): void {
  showArea('sidebar', 'search');
  askSearch(change);
}

const LONGEST = 200;

/** Chữ đang bôi chọn trong một khung soạn thường là chữ sắp đi tìm. */
function selected(): string {
  const active = document.activeElement;
  // Ô nhập một dòng có thể là ô mật khẩu đang hiện ra, nên không lấy chữ từ đó.
  if (active instanceof HTMLInputElement) return '';
  const text =
    active instanceof HTMLTextAreaElement
      ? active.value.slice(active.selectionStart, active.selectionEnd)
      : (window.getSelection()?.toString() ?? '');
  return text.includes('\n') || text.length > LONGEST ? '' : text;
}

export const search: Feature = {
  id: 'search',
  english,
  sidebar: [
    { id: 'search', title: () => t('Tìm kiếm'), icon: Search, order: 30, component: SearchView },
  ],
  commands: [
    {
      id: 'search.open',
      title: () => t('Tìm trong workspace'),
      shortcut: 'Mod+Shift+F',
      icon: Search,
      menu: ['view', 120],
      run: () => {
        const text = selected();
        openSearch(text ? { text } : {});
      },
    },
    {
      id: 'search.undo',
      title: () => t('Hoàn tác lần thay gần nhất'),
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
              node.kind === 'collection'
                ? t('Tìm trong collection này')
                : t('Tìm trong folder này'),
            icon: Search,
            onSelect: () => openSearch({ within: node.id }),
          },
        ];
      },
    },
  ],
  paletteFallbacks: [
    {
      id: 'search',
      order: 10,
      icon: Search,
      title: (text) => t('Tìm “{text}” trong cả workspace', { text }),
      run: (text) => openSearch({ text, within: null }),
    },
  ],
  searchPlaces,
};

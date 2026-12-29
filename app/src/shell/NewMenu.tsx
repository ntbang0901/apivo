import { create } from 'zustand';
import { MenuAt, type Point } from '@/ui/Menu';
import { creatorSearch, groupedCreators } from './creators';

const useNewMenu = create<{ at: Point | null }>(() => ({ at: null }));

/**
 * Opens right under the sidebar's new button. With the sidebar hidden it opens at the top corner of the
 * editor.
 */
export function openNewMenu(): void {
  const button = document.querySelector<HTMLElement>('[data-new]');
  if (button?.checkVisibility()) {
    button.click();
    return;
  }
  const area = document.querySelector('[data-tabset-active] [data-tabset-header]');
  const { left, bottom } = area?.getBoundingClientRect() ?? new DOMRect(8, 40, 0, 0);
  useNewMenu.setState({ at: { x: left + 6, y: bottom } });
}

export function NewMenu() {
  const at = useNewMenu((state) => state.at);
  return (
    at && (
      <MenuAt
        items={groupedCreators()}
        search={creatorSearch()}
        at={at}
        onClose={() => useNewMenu.setState({ at: null })}
      />
    )
  );
}

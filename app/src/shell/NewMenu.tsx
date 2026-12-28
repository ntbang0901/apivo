import { create } from 'zustand';
import { MenuAt, type Point } from '@/ui/Menu';
import { creatorSearch, groupedCreators } from './creators';

const useNewMenu = create<{ at: Point | null }>(() => ({ at: null }));

/** Mở ngay dưới nút tạo mới của thanh bên. Thanh bên đang cất thì mở ở góc trên của phần soạn. */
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

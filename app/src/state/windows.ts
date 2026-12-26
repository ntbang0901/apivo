import { followDraft } from './docs';
import { onEngine } from './events';
import { WINDOW } from './own';
import { allTabs, removeTab } from './tabs';

/** Mọi cửa sổ cùng mở một workspace thấy cùng những chữ chưa lưu. */
onEngine('draftChanged', async ({ id, window }) => {
  if (window === WINDOW) return;
  if ((await followDraft(id)) !== 'gone') return;
  const tab = allTabs().find((tab) => tab.type === 'item' && tab.id === id);
  removeTab(tab ?? { type: 'item', id });
});

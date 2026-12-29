import { followDraft } from './docs';
import { onEngine } from './events';
import { WINDOW } from './own';
import { discardTab } from './tabs';

/** Every window on one workspace sees the same unsaved text. */
onEngine('draftChanged', async ({ id, window }) => {
  if (window === WINDOW) return;
  if ((await followDraft(id)) === 'gone') discardTab(id);
});

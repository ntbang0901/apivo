import { create } from 'zustand';
import { t } from '@/i18n';
import { recall, recallAll, remember, restoreAll, useMemory } from '@/state/memory';
import { joinPanes, restoreModel } from '@/state/panes';
import { changeSettings, useSettings } from '@/state/settings';
import { useTabs } from '@/state/tabs';
import { toast } from '@/ui/toast';
import { OPEN_SECTIONS } from './openSections';

const SWAPPED = 'sides swapped';
const FOCUS = 'focus mode';
const PANE = 'request pane';

/** Đang thấy cả hai nửa của request, hay chỉ một nửa được phóng to. */
export type Pane = 'both' | 'request' | 'response';

export const useSwapped = (): boolean => useMemory(SWAPPED, false, 'app')[0];
export const swapSides = (): void => remember(SWAPPED, !recall(SWAPPED, false, 'app'), 'app');

export const useFocusMode = (): boolean => useMemory(FOCUS, false)[0];
export const isFocusing = (): boolean => recall(FOCUS, false);
export const toggleFocusMode = (): void => remember(FOCUS, !isFocusing());
export function leaveFocusMode(): void {
  if (isFocusing()) toggleFocusMode();
}

export const usePane = (): Pane => useMemory<Pane>(PANE, 'both')[0];
export const showPane = (pane: Pane): void => remember(PANE, pane);
/** Phóng to một nửa, hoặc trả lại cả hai nếu nó đang được phóng to. */
export const togglePane = (pane: Pane): void =>
  showPane(recall<Pane>(PANE, 'both') === pane ? 'both' : pane);

/** Tăng lên thì các khung đọc lại cỡ của chúng. */
export const useLayoutVersion = create<{ version: number }>(() => ({ version: 0 }));
const redraw = () => useLayoutVersion.setState(({ version }) => ({ version: version + 1 }));

const isLayout = {
  app: (key: string) => key.startsWith('size ') || key.startsWith('bar ') || key === SWAPPED,
  workspace: (key: string) =>
    [FOCUS, PANE, OPEN_SECTIONS, 'sidebar', 'drawer', 'sidePanel'].includes(key) ||
    key.startsWith('last '),
};

/** Mọi khung về như lúc mới cài. Không đóng tab nào, chỉ dồn chúng về một khung. */
export function resetLayout(): void {
  const before = {
    app: recallAll('app', isLayout.app),
    workspace: recallAll('workspace', isLayout.workspace),
    model: useTabs.getState().model,
    layout: useSettings.getState().requestLayout,
  };
  const forget = (values: Record<string, unknown>) =>
    Object.fromEntries(Object.keys(values).map((key) => [key, null]));
  restoreAll('app', forget(before.app));
  restoreAll('workspace', forget(before.workspace));
  joinPanes();
  changeSettings({ requestLayout: 'rows' });
  redraw();
  toast(t('Đã đặt lại bố cục'), {
    kind: 'ok',
    action: {
      label: t('Hoàn tác'),
      run: () => {
        restoreAll('app', before.app);
        restoreAll('workspace', before.workspace);
        restoreModel(before.model);
        changeSettings({ requestLayout: before.layout });
        redraw();
      },
    },
  });
}

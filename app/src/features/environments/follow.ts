import { t } from '@/i18n';
import { collectionOf, pinsOf } from '@/state/pins';
import { useSession } from '@/state/session';
import { type TabData, useTabs } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { activeEnvironment, chooseEnvironment, hasChosenEnvironment } from '@/state/variables';
import { toast } from '@/ui/toast';

/** Collection người dùng đang làm việc. Ghé qua một môi trường hay trang cài đặt thì vẫn là nó. */
let current: string | null = null;
/** Những collection mà người dùng đã không muốn môi trường mặc định, tới khi tắt app. */
let refused = new Set<string>();
let hide: (() => void) | undefined;

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  current = null;
  refused = new Set();
  hide?.();
});

function follow(active: TabData | null): void {
  const collection = active?.type === 'item' ? collectionOf(active.id) : null;
  if (!collection || collection === current) return;
  const isFirst = current === null;
  current = collection;
  hide?.();
  // Vừa mở workspace thì môi trường đang bật là cái người dùng đã chọn lần trước.
  if (refused.has(collection) || (isFirst && hasChosenEnvironment())) return;
  const pins = pinsOf(collection);
  const before = activeEnvironment();
  const [preferred] = pins;
  if (!preferred || (before && pins.includes(before))) return;
  chooseEnvironment(preferred);
  hide = toast(t('Đã chuyển sang môi trường {name}', { name: nodeOf(preferred)?.name ?? '' }), {
    description: t('Đây là môi trường mặc định của {collection}.', {
      collection: nodeOf(collection)?.name ?? '',
    }),
    action: {
      label: t('Quay lại§môi trường trước'),
      run: () => {
        refused.add(collection);
        chooseEnvironment(before);
      },
    },
  });
}

useTabs.subscribe(({ active }, before) => {
  if (active !== before.active) follow(active);
});

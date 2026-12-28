import { create } from 'zustand';
import { createItem, duplicateItems, moveItems } from '@/features/parts/items';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { blankEnvironment } from '@/state/blank';
import { openItem, openTab } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { activeEnvironment, chooseEnvironment } from '@/state/variables';

/** Dòng đang đổi tên trong thanh bên, và menu chọn môi trường ở thanh tiêu đề. */
export const useEnvironmentsView = create<{ renaming: string | null; picking: boolean }>(() => ({
  renaming: null,
  picking: false,
}));

/** Tạo xong thì mở ra để điền biến, và cho đặt tên ngay trong thanh bên. */
export async function addEnvironment(): Promise<void> {
  const doc = { kind: 'environment' as const, ...blankEnvironment(t('New environment')) };
  const id = await createItem(doc, {});
  if (!id) return;
  if (!activeEnvironment()) chooseEnvironment(id);
  showArea('sidebar', 'environments');
  openItem(id);
  useEnvironmentsView.setState({ renaming: id });
}

export async function duplicateEnvironment(id: string): Promise<void> {
  const [copy] = await duplicateItems([id]);
  if (!copy) return;
  openItem(copy);
  useEnvironmentsView.setState({ renaming: copy });
}

export const COMPARE = 'compare-environments';
export const openCompare = (): void => openTab({ type: COMPARE, id: COMPARE });

/** `step` tính trên danh sách đang thấy: -1 là lên một dòng. */
export async function shiftEnvironment(id: string, step: 1 | -1): Promise<void> {
  const { environments } = useTree.getState();
  const index = environments.indexOf(id);
  // Chỗ đặt được đếm khi phần tử còn đứng ở chỗ cũ, nên đi xuống phải qua mặt cả dòng kế tiếp.
  await moveItems([id], { index: step < 0 ? index - 1 : index + 2 });
}

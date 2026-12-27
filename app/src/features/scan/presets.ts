import type { ScanFinding } from '@/engine/api';
import { call } from '@/engine/client';
import { openPresets } from '@/features/parts/headerPresets/PresetDialog';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';

/** Mẫu header nằm ở đây chứ không phải trong một phần tử của cây. */
const MANIFEST = 's1post.yaml';

type Place = Pick<ScanFinding, 'item' | 'field'>;

export const isManifest = ({ item }: Pick<Place, 'item'>): boolean => item === MANIFEST;

/** Chỗ này là một header của một mẫu. */
export const isInPreset = (place: Place): boolean => isManifest(place) && place.field !== '';

/** Mở khung sửa của mẫu có header này. Không biết tên mẫu thì mở mẫu đầu tiên có nó. */
export async function openPresetWith(field: string, name?: string): Promise<void> {
  await attempt(t('Chưa mở được mẫu'), async () => {
    const all = await call('presets.list');
    const holding = all.filter(({ headers }) =>
      headers.some((header) => header.name === field && header.value),
    );
    const start = holding.find((preset) => preset.name === name) ?? holding[0];
    if (!start) throw new Error(t('Không còn mẫu nào có header {name}', { name: field }));
    void openPresets({ rows: [], variables: [], onInsert: () => {}, start });
  });
}

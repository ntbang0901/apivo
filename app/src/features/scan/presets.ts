import { MANIFEST } from '@/brand/name';
import type { ScanFinding } from '@/engine/api';
import { call } from '@/engine/client';
import { openPresets } from '@/features/parts/headerPresets/PresetDialog';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';

type Place = Pick<ScanFinding, 'item' | 'field'>;

export const isManifest = ({ item }: Pick<Place, 'item'>): boolean => item === MANIFEST;

/** File không thuộc phần tử nào thì gọi bằng đường dẫn, và app không mở được. */
export const isPlainFile = (place: Pick<Place, 'item'>): boolean =>
  isManifest(place) || place.item.includes('/');

/** Chỗ này là một header của một mẫu. Mẫu nằm ngay trong file của workspace, không phải một phần tử. */
export const isInPreset = (place: Place): boolean => isManifest(place) && place.field !== '';

/** Mở khung sửa của mẫu có header này. Không biết tên mẫu thì mở mẫu đầu tiên có nó. */
export async function openPresetWith(field: string, name?: string): Promise<void> {
  await attempt(t("Couldn't open the preset"), async () => {
    const all = await call('presets.list');
    const holding = all.filter(({ headers }) =>
      headers.some((header) => header.name === field && header.value),
    );
    const start = holding.find((preset) => preset.name === name) ?? holding[0];
    if (!start) throw new Error(t('No preset has the header {name} anymore', { name: field }));
    void openPresets({ rows: [], variables: [], onInsert: () => {}, start });
  });
}

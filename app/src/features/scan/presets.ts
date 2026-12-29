import { MANIFEST } from '@/brand/name';
import type { ScanFinding } from '@/engine/api';
import { call } from '@/engine/client';
import { openPresets } from '@/features/parts/headerPresets/PresetDialog';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';

type Place = Pick<ScanFinding, 'item' | 'field'>;

export const isManifest = ({ item }: Pick<Place, 'item'>): boolean => item === MANIFEST;

/** A file belonging to no item is called by its path, and the app cannot open it. */
export const isPlainFile = (place: Pick<Place, 'item'>): boolean =>
  isManifest(place) || place.item.includes('/');

/** This place is a header of a preset. Presets live in the workspace file, not an item. */
export const isInPreset = (place: Place): boolean => isManifest(place) && place.field !== '';

/**
 * Opens the editor of the preset with this header. With an unknown name it opens the first preset having it.
 */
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

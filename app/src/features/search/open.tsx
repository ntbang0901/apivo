import { CodeEditor } from '@/editor/CodeEditor';
import { ItemContext } from '@/editor/place';
import type { Doc, SearchHit, SearchItem } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { hasPlace, openPlace } from '@/shell/openPlace';
import { contributions } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { valueText } from '@/state/localValues';
import { reveal } from '@/state/reveal';
import { useSettings } from '@/state/settings';
import { openItem } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { toastError } from '@/ui/toast';
import type { Row } from './rows';
import styles from './SearchView.module.css';

export function describe(hit: SearchHit): string[] {
  const place = contributions('searchPlaces').find(({ id }) => id === hit.place);
  return place?.describe(hit) ?? hit.names;
}

/** `focus` là `false` khi người dùng đang đi trong danh sách bằng phím. */
export async function openRow(row: Row, focus: boolean): Promise<void> {
  const { item } = row;
  if (row.type !== 'hit') {
    openItem(item.id, { preview: useSettings.getState().previewTabs });
    return;
  }
  if (hasPlace(item.kind, row.hit.pointer)) await openPlace(item.id, row.hit, focus);
  else await showText(item, row.hit);
}

/** Chỗ chưa có khung sửa riêng, như trong ví dụ và body đã lưu, thì xem ngay ở đây. */
async function showText(item: SearchItem, hit: SearchHit): Promise<void> {
  try {
    const doc = docOf(item.id)?.doc ?? (await call('item.read', { id: item.id })).doc;
    const text = textAt(doc, hit.pointer);
    const title = describe(hit).join(' · ');
    const { pointer, from, to } = hit;
    reveal({ id: item.id, pointer, from, to, focus: true });
    await openDialog((close) => (
      <Dialog
        title={title}
        description={t('Trong {name}. Chỗ này chỉ để xem.', { name: item.name })}
        size="lg"
        onClose={() => close()}
        extra={
          <Button
            onClick={() => {
              close();
              openItem(item.id);
            }}
          >
            {t('Mở {name}', { name: item.name })}
          </Button>
        }
      >
        <ItemContext value={item.id}>
          <div className={styles.viewer} data-first-focus tabIndex={-1}>
            <CodeEditor label={title} value={text} place={pointer} />
          </div>
        </ItemContext>
      </Dialog>
    ));
  } catch (error) {
    toastError(t('Chưa mở được'), error);
  }
}

/** Chữ ở một JSON pointer. */
export function textAt(doc: Doc, pointer: string): string {
  let value: unknown = doc;
  for (const part of pointer.split('/').slice(1)) {
    const key = part.replaceAll('~1', '/').replaceAll('~0', '~');
    value = (value as Record<string, unknown> | undefined)?.[key];
  }
  return valueText((value ?? null) as Parameters<typeof valueText>[0]);
}

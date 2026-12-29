import { CodeEditor } from '@/editor/CodeEditor';
import { ItemContext } from '@/editor/place';
import type { Kind, SearchHit } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { hasPlace, openPlace } from '@/shell/openPlace';
import { contributions } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { revealIn, type TextSpot, textAt } from '@/state/reveal';
import { openItem } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { toastError } from '@/ui/toast';
import styles from './openHit.module.css';
import { titleOf } from './titles';

type Place = Pick<SearchHit, 'place' | 'pointer' | 'names' | 'line'>;

/** Describes a place in an item in words, for example `Header · Authorization`. */
export function describePlace(hit: Place): string {
  const place = contributions('searchPlaces').find(({ id }) => id === hit.place);
  return (place?.describe(hit) ?? hit.names).join(' · ');
}

/** `focus` is `false` while the user walks the list by keyboard. */
export async function openHit(
  item: { id: string; kind: Kind; name: string },
  hit: Place & TextSpot,
  focus = true,
): Promise<void> {
  if (hasPlace(item.kind, hit.pointer)) await openPlace(item.id, hit, focus);
  else await showText(item, hit);
}

/** Places with no editor of their own, like inside examples and saved bodies, are viewed right here. */
async function showText(item: { id: string; name: string }, hit: Place & TextSpot): Promise<void> {
  try {
    const doc = docOf(item.id)?.doc ?? (await call('item.read', { id: item.id })).doc;
    const text = textAt(doc, hit.pointer);
    const title = describePlace(hit);
    const name = titleOf(item);
    const { pointer, from, to } = hit;
    revealIn(doc, { id: item.id, pointer, from, to, focus: true });
    await openDialog((close) => (
      <Dialog
        title={title}
        description={t('In {name}. This is view only.', { name })}
        size="lg"
        onClose={() => close()}
        extra={
          <Button
            onClick={() => {
              close();
              openItem(item.id);
            }}
          >
            {t('Open {name}', { name })}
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
    toastError(t("Couldn't open it"), error);
  }
}

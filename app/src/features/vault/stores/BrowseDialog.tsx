import { useState } from 'react';
import type { KeystoreView } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { isFields, type Level, StoreBrowser } from './StoreBrowser';

/** Chooses a place in the store. `null` when the user gives up. */
export async function browseForPlace(store: KeystoreView): Promise<string | null> {
  const picked = await openDialog<string>((close) => <Browse store={store} close={close} />);
  return picked ?? null;
}

function Browse({ store, close }: { store: KeystoreView; close: (place?: string) => void }) {
  const [path, setPath] = useState<Level[]>([]);
  const at = path.at(-1)?.at ?? '';
  return (
    <Dialog
      title={t('Choose from “{name}”', { name: store.name })}
      onClose={() => close()}
      size="md"
      extra={
        isFields(store, at) && (
          <Button onClick={() => close(at)}>{t('Use the whole secret, no field')}</Button>
        )
      }
    >
      <StoreBrowser
        store={store}
        path={path}
        onPath={setPath}
        onPick={([entry]) => close(entry?.place)}
      />
    </Dialog>
  );
}

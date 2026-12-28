import { Bookmark, Plus } from 'lucide-react';
import type { BodyDoc, SavedBody } from '@/engine/api';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { equal } from '@/state/equal';
import { Button } from '@/ui/Button';
import { ask } from '@/ui/dialogs';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { toast } from '@/ui/toast';

/** Nhiều body cho cùng một request, để thử các trường hợp mà không phải nhân bản request. */
export function SavedBodies({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  if (!doc) return null;
  const { body, savedBodies } = doc;
  const current = savedBodies.find((saved) => equal(saved.body, body));
  return (
    <Menu align="end" items={() => entries(id, body, savedBodies)}>
      <Button size="sm" variant="ghost" icon={Bookmark}>
        {current?.name ?? t('Saved bodies')}
      </Button>
    </Menu>
  );
}

function entries(id: string, body: BodyDoc, savedBodies: SavedBody[]): MenuEntry[] {
  const update = (list: SavedBody[]) => editDoc<'request'>(id, { savedBodies: list });
  const use = (saved: SavedBody) => {
    editDoc<'request'>(id, { body: saved.body });
    toast(t('Switched to body {name}', { name: saved.name }), {
      action: { label: t('Undo'), run: () => editDoc<'request'>(id, { body }) },
    });
  };
  const add = async () => {
    const name = await ask({
      title: t('Save the current body'),
      label: t('Name'),
      placeholder: t('For example: missing email'),
      submitLabel: t('Save'),
    });
    if (!name) return;
    update([...savedBodies.filter((saved) => saved.name !== name), { name, body }]);
  };
  const has = savedBodies.length > 0;
  return [
    ...savedBodies.map((saved) => ({
      label: saved.name,
      checked: equal(saved.body, body),
      onSelect: () => use(saved),
    })),
    has && '-',
    { label: t('Save the current body…'), icon: Plus, onSelect: () => void add() },
    has && {
      label: t('Overwrite with the current body'),
      items: savedBodies.map((saved) => ({
        label: saved.name,
        onSelect: () => update(savedBodies.map((one) => (one === saved ? { ...one, body } : one))),
      })),
    },
    has && {
      label: t('Delete'),
      items: savedBodies.map((saved) => ({
        label: saved.name,
        danger: true,
        onSelect: () => update(savedBodies.filter((one) => one !== saved)),
      })),
    },
  ];
}

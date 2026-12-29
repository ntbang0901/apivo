import { BookmarkPlus } from 'lucide-react';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { saveAsExample, useSaves } from './save';
import { useShown } from './show';

/** Saves the response being viewed as an example. */
export function SaveTool({ id }: { id: string }) {
  const canSave = useSends(({ reports }) => Boolean(reports[id]?.response));
  const isBusy = useSaves(({ busy }) => id in busy);
  const shortcut = useShortcut('example.save');
  const isExample = useShown(id) !== null;
  if (!canSave || isExample) return null;
  return (
    <Button
      size="sm"
      variant="ghost"
      icon={BookmarkPlus}
      shortcut={shortcut}
      busy={isBusy}
      aria-label={t('Save as example')}
      // When too narrow it stays in the "…" menu.
      data-shed="8"
      onClick={() => void saveAsExample(id)}
    >
      <span data-shed="1">{t('Save as example')}</span>
    </Button>
  );
}

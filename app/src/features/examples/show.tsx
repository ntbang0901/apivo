import { BookOpen, X } from 'lucide-react';
import { create } from 'zustand';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { exampleOf, openOwner, useExample } from '@/state/examples';
import { clearReport, showReport, useSends } from '@/state/send';
import { openExample } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { attempt } from '../parts/items';
import styles from './Notices.module.css';

/** Khung response đang hiện một ví dụ chứ không phải kết quả gửi. Theo ID của kết quả. */
const useShows = create<Record<string, string>>(() => ({}));

/** ID của ví dụ đang hiện trong khung response của request này. */
export function useShown(id: string): string | null {
  const report = useSends(({ reports }) => reports[id]?.id ?? '');
  return useShows((shows) => shows[report] ?? null);
}

export function shownExample(id: string): string | null {
  const report = useSends.getState().reports[id]?.id ?? '';
  return useShows.getState()[report] ?? null;
}

/** Hiện một ví dụ ở khung response, để xem trước hình dạng mà không phải gửi. */
export async function showExample(id: string, example: string): Promise<void> {
  await attempt(t("Couldn't open this example"), async () => {
    const isHere = whileHere();
    await openOwner(example);
    const known = exampleOf(example);
    if (!known) return;
    const report = await call('example.show', { example: known.example });
    if (!isHere()) return;
    useShows.setState({ [report.id]: example });
    showReport(id, report);
  });
}

/** Trong khung response còn trống. */
export function ShowExample({ id }: { id: string }) {
  const examples = useDoc<'request'>(id)?.examples ?? [];
  const [first] = examples;
  if (!first) return null;
  if (examples.length === 1) {
    return (
      <Button
        size="sm"
        variant="ghost"
        icon={BookOpen}
        onClick={() => void showExample(id, first.id)}
      >
        {t('View example “{name}”', { name: namedOr(first.name) })}
      </Button>
    );
  }
  return (
    <Menu
      align="center"
      items={examples.map(({ id: example, name }) => ({
        label: namedOr(name),
        onSelect: () => void showExample(id, example),
      }))}
    >
      <Button size="sm" variant="ghost" icon={BookOpen}>
        {t('View an example')}
      </Button>
    </Menu>
  );
}

/** Nói rõ đây là ví dụ, để không ai tưởng server vừa trả lời như vậy. */
export function ShownNotice({ id }: { id: string }) {
  const example = useShown(id);
  return example ? <Shown id={id} example={example} /> : null;
}

function Shown({ id, example }: { id: string; example: string }) {
  const known = useExample(example)?.example;
  const name = known?.name;
  return (
    <Banner>
      <div className={styles.line}>
        <div className={styles.words}>
          <strong>
            {name === undefined
              ? t('This is an example. The request has not been sent')
              : t('This is the example “{name}”. The request has not been sent', { name })}
          </strong>
        </div>
        <div className={styles.actions}>
          {name !== undefined && (
            <Button size="sm" onClick={() => openExample(example)}>
              {t('Open example')}
            </Button>
          )}
          <IconButton
            label={t('Stop viewing the example')}
            icon={X}
            size="sm"
            onClick={() => clearReport(id)}
          />
        </div>
      </div>
      {known?.response.cut && (
        <p className={styles.note}>{t('The example only keeps the start of the body')}</p>
      )}
    </Banner>
  );
}

import { Flag, X } from 'lucide-react';
import { useState } from 'react';
import { t } from '@/i18n';
import { useExample } from '@/state/examples';
import { useSends } from '@/state/send';
import { openExample } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { renameExample, setBaseline } from '../parts/examples';
import styles from './Notices.module.css';
import { forgetSaved, type Saved, useSaves } from './save';

/** Vừa lưu xong: đổi tên tại chỗ, mở ra, hoặc đặt làm mốc. Gửi lại là dải này tự đi. */
export function SavedNotice({ id }: { id: string }) {
  const saved = useSaves(({ done }) => done[id]);
  const isShown = useSends(({ reports }) => reports[id]?.id === saved?.report);
  return saved && isShown ? <Done key={saved.example} id={id} saved={saved} /> : null;
}

function Done({ id, saved }: { id: string; saved: Saved }) {
  const known = useExample(saved.example);
  const [text, setText] = useState<string | null>(null);
  if (!known) return null;
  const { name, baseline } = known.example;
  const done = () => {
    if (text?.trim() && text.trim() !== name) void renameExample(id, saved.example, text.trim());
    setText(null);
  };
  return (
    <Banner kind="ok">
      <div className={styles.line}>
        <div className={styles.words}>
          <strong>{t('Đã lưu ví dụ')}</strong>
          <TextField
            label={t('Tên ví dụ')}
            showLabel={false}
            size="sm"
            selectOnFocus
            className={styles.name}
            value={text ?? name}
            onChange={setText}
            onBlur={done}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              if (event.key === 'Enter') event.currentTarget.blur();
              if (event.key === 'Escape') setText(null);
            }}
          />
        </div>
        <div className={styles.actions}>
          <Button size="sm" onClick={() => openExample(saved.example)}>
            {t('Mở ví dụ')}
          </Button>
          {!baseline && (
            <Button
              size="sm"
              icon={Flag}
              title={t('Lần gửi sau sẽ được so với ví dụ này')}
              onClick={() => void setBaseline(id, saved.example, true)}
            >
              {t('Đặt làm mốc')}
            </Button>
          )}
          <IconButton label={t('Cất dải này')} icon={X} size="sm" onClick={() => forgetSaved(id)} />
        </div>
      </div>
      <Hidden saved={saved} />
    </Banner>
  );
}

function Hidden({ saved: { masked, bodyDropped } }: { saved: Saved }) {
  if (bodyDropped) {
    return (
      <p className={styles.note}>
        {t('Body không được giữ, vì là dữ liệu nhị phân có chứa giá trị bí mật.')}
      </p>
    );
  }
  if (!masked) return null;
  return (
    <p className={styles.note}>
      {t('Đã che {count} chỗ có giá trị bí mật trước khi ghi vào file.', { count: masked })}
    </p>
  );
}

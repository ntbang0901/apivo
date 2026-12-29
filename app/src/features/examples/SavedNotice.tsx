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

/** Just saved: rename in place, open, or set as baseline. Sending again dismisses this bar. */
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
          <strong>{t('Example saved')}</strong>
          <TextField
            label={t('Example name')}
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
            {t('Open example')}
          </Button>
          {!baseline && (
            <Button
              size="sm"
              icon={Flag}
              title={t('The next send will be compared with this example')}
              onClick={() => void setBaseline(id, saved.example, true)}
            >
              {t('Set as baseline')}
            </Button>
          )}
          <IconButton label={t('Dismiss')} icon={X} size="sm" onClick={() => forgetSaved(id)} />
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
        {t('The body was left out because it is binary data that contains a secret value.')}
      </p>
    );
  }
  if (!masked) return null;
  return (
    <p className={styles.note}>
      {t('Masked {count} {count:secret value|secret values} before writing to the file.', {
        count: masked,
      })}
    </p>
  );
}

import { useId, useState } from 'react';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import styles from './stores.module.css';

/** Khi Vault không cho hỏi secret nằm ở đâu: người dùng nói rõ mount, loại và đường dẫn. */
export function Mount({ place, onPlace }: { place: string; onPlace: (place: string) => void }) {
  // Tên trường được có dấu #.
  const [front = '', ...fields] = place.split('#');
  const field = fields.length ? `#${fields.join('#')}` : '';
  const [first = '', ...rest] = front.split('/');
  const [engine, setEngine] = useState<'kv2' | 'kv1' | 'raw'>('kv2');
  const [mount, setMount] = useState(first);
  const [path, setPath] = useState(rest.join('/'));
  const id = useId();
  const use = () => {
    const written = engine === 'raw' ? `raw:${path}` : `${engine}:${mount}:${path}`;
    onPlace(`${written}${field}`);
  };
  return (
    <div className={styles.mount}>
      <Field id={id} label={t('Type')}>
        <Select
          id={id}
          label={t('Type')}
          value={engine}
          options={[
            { value: 'kv2' as const, label: 'KV 2' },
            { value: 'kv1' as const, label: 'KV 1' },
            { value: 'raw' as const, label: t('Read directly (dynamic secret)') },
          ]}
          onChange={setEngine}
        />
      </Field>
      {engine !== 'raw' && <TextField label="Mount" value={mount} onChange={setMount} mono />}
      <TextField label={t('Path')} value={path} onChange={setPath} mono />
      <Button
        size="sm"
        disabled={!path.trim() || (engine !== 'raw' && !mount.trim())}
        onClick={use}
      >
        {t('Use this location')}
      </Button>
    </div>
  );
}

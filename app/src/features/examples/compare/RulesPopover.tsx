import { SlidersHorizontal, X } from 'lucide-react';
import { type FormEvent, useState } from 'react';
import type { CompareRules } from '@/engine/api';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Popover } from '@/ui/Popover';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import styles from './compare.module.css';
import { type RulesChange, withIgnored, withoutIgnored } from './rules';

interface Props {
  rules: CompareRules;
  /** Name of the example holding these comparison rules. `null` when neither side is an example. */
  holder: string | null;
  /** Ignore lines that could not be understood. */
  unread: string[];
  onChange: (change: RulesChange) => void;
}

/** Comparison rules: what to ignore, and whether order counts. */
export function RulesPopover({ rules, holder, unread, onChange }: Props) {
  const count = rules.ignored.length;
  return (
    <Popover
      title={t('Comparison rules')}
      trigger={
        <Button size="sm" variant="ghost" icon={SlidersHorizontal}>
          {count ? t('Comparison rules, {count} ignored', { count }) : t('Comparison rules')}
        </Button>
      }
    >
      <div className={styles.rules}>
        <Checkbox
          label={t('Ignore the order of array items')}
          checked={rules.anyOrder}
          onChange={(anyOrder) => onChange((now) => ({ ...now, anyOrder }))}
        />
        <Checkbox
          label={t('Count reordered keys as differences')}
          checked={rules.keyOrder}
          onChange={(keyOrder) => onChange((now) => ({ ...now, keyOrder }))}
        />
        <Key value={rules.key} onChange={(key) => onChange((now) => ({ ...now, key }))} />
        <Ignored rules={rules} unread={unread} onChange={onChange} />
        <p className={styles.note}>
          {holder
            ? t(
                'Stored with the example “{name}”, so everyone who opens this workspace compares the same way.',
                {
                  name: holder,
                },
              )
            : t(
                'Used only in this view. When one side is an example, the rules are stored with it.',
              )}
        </p>
      </div>
    </Popover>
  );
}

function Key({ value, onChange }: { value: string; onChange: (key: string) => void }) {
  const [text, setText] = useState<string | null>(null);
  const done = () => {
    if (text !== null && text.trim() !== value) onChange(text.trim());
    setText(null);
  };
  return (
    <TextField
      label={t('Match array items by field')}
      hint={t('For example id. Leave empty to match by similarity.')}
      size="sm"
      mono
      value={text ?? value}
      onChange={setText}
      onBlur={done}
      onKeyDown={(event) => {
        if (event.key === 'Enter' && !event.nativeEvent.isComposing) done();
      }}
    />
  );
}

function Ignored({ rules, unread, onChange }: Omit<Props, 'holder'>) {
  const [text, setText] = useState('');
  const add = (event: FormEvent) => {
    event.preventDefault();
    if (!text.trim()) return;
    onChange((now) => withIgnored(now, text.trim()));
    setText('');
  };
  return (
    <section aria-label={t('Ignored places')} className={styles.ignored}>
      <h4>{t('Ignored places')}</h4>
      <ul>
        {rules.ignored.map((place) => (
          <li key={place}>
            <code title={place}>{place}</code>
            {unread.includes(place) && <em>{t('not understood')}</em>}
            <IconButton
              label={t('Stop ignoring {place}', { place })}
              icon={X}
              size="sm"
              onClick={() => onChange((now) => withoutIgnored(now, place))}
            />
          </li>
        ))}
      </ul>
      <form className={styles.add} onSubmit={add}>
        <TextField
          label={t('Add a place to ignore')}
          showLabel={false}
          size="sm"
          mono
          placeholder="$.items[*].id"
          value={text}
          onChange={setText}
        />
        <Button size="sm" type="submit" disabled={!text.trim()}>
          {t('Add')}
        </Button>
      </form>
    </section>
  );
}

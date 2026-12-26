import { SlidersHorizontal } from 'lucide-react';
import type { JsonValue, SnippetTarget } from '@/engine/api';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Popover } from '@/ui/Popover';
import { Switch } from '@/ui/Toggle';
import { OptionFields } from '../parts/OptionFields';
import { OPTION_TEXTS } from './options';
import styles from './SnippetView.module.css';
import { useResolve, useStyles } from './state';

interface Props {
  target: SnippetTarget;
  secrets: boolean;
  /** `null` khi mã luôn viết giá trị đúng như trong request, không có gì để chọn. */
  onSecrets: ((secrets: boolean) => void) | null;
}

/** Cách viết mã: chọn giá trị nào được đưa vào, rồi tới cách trình bày của riêng đích này. */
export function StyleMenu({ target, secrets, onSecrets }: Props) {
  const [resolve, setResolve] = useResolve();
  const [all, setAll] = useStyles();
  const values = all[target.id] ?? {};
  const change = (id: string, value: JsonValue) => {
    const { [id]: _, ...rest } = values;
    const isDefault = target.options.some((spec) => spec.id === id && spec.default === value);
    setAll({ ...all, [target.id]: isDefault ? rest : { ...rest, [id]: value } });
  };
  return (
    <Popover
      title={t('Cách viết mã')}
      trigger={<IconButton label={t('Cách viết mã')} icon={SlidersHorizontal} />}
    >
      <div className={styles.options}>
        {onSecrets && (
          <>
            <Switch
              label={t('Thay biến bằng giá trị')}
              hint={t('Tắt thì giữ nguyên mọi {{biến}}')}
              checked={resolve}
              onChange={setResolve}
            />
            <Switch
              label={t('Kèm giá trị bí mật')}
              hint={t('Tự tắt khi chuyển sang request khác')}
              checked={secrets}
              onChange={onSecrets}
            />
            <hr className={styles.line} />
          </>
        )}
        <OptionFields
          specs={target.options}
          texts={OPTION_TEXTS}
          values={values}
          onChange={change}
        />
        <Button
          size="sm"
          className={styles.reset}
          disabled={!Object.keys(values).length}
          onClick={() => setAll({ ...all, [target.id]: {} })}
        >
          {t('Về cách viết mặc định')}
        </Button>
      </div>
    </Popover>
  );
}

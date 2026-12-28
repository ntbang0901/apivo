import { FileWarning, LayoutTemplate, Trash2 } from 'lucide-react';
import { useId } from 'react';
import type { TemplateInfo } from '@/engine/api';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import styles from './TemplateList.module.css';

interface Props {
  list: TemplateInfo[];
  current: string;
  onChoose: (id: string) => void;
  onRemove: (template: TemplateInfo) => void;
}

/** Mẫu của người dùng đứng trên, mẫu có sẵn đứng dưới. */
export function TemplateList({ list, ...rest }: Props) {
  const group = useId();
  const mine = list.filter((one) => one.mine);
  const builtIn = list.filter((one) => !one.mine);
  return (
    <div className={styles.list}>
      {mine.length > 0 && <Group title={t('Your templates')} list={mine} group={group} {...rest} />}
      <Group title={t('Built in')} list={builtIn} group={group} {...rest} />
    </div>
  );
}

interface GroupProps extends Props {
  title: string;
  /** Hai nhóm chung một tên để phím mũi tên đi được từ nhóm này sang nhóm kia. */
  group: string;
}

function Group({ title, group, list, current, onChoose, onRemove }: GroupProps) {
  return (
    <fieldset className={styles.group}>
      <legend>{title}</legend>
      {list.map((template) => {
        const { id, name, mine, problem, requests } = template;
        const Icon = problem ? FileWarning : LayoutTemplate;
        return (
          <div key={id} className={styles.row}>
            <label>
              <input
                type="radio"
                className="sr-only"
                name={group}
                data-first-focus={id === current || undefined}
                checked={id === current}
                onChange={() => onChoose(id)}
              />
              <Icon size={14} aria-hidden />
              <span className={styles.name} title={name}>
                {name}
              </span>
              {!problem && (
                <span
                  className={styles.count}
                  title={t('{count} {count:request|requests}', { count: requests })}
                >
                  {requests}
                </span>
              )}
            </label>
            {mine && (
              <IconButton
                label={t('Delete the template “{name}”', { name })}
                icon={Trash2}
                size="sm"
                onClick={() => onRemove(template)}
              />
            )}
          </div>
        );
      })}
    </fieldset>
  );
}

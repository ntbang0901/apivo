import { Tooltip } from '@/ui/Tooltip';
import styles from './HeaderName.module.css';
import { explainHeader } from './headerDocs';

/** Tên header. Header quen thuộc thì rê chuột hoặc Tab tới sẽ có lời giải thích. */
export function HeaderName({ name }: { name: string }) {
  const about = explainHeader(name);
  if (!about) return name;
  return (
    <Tooltip content={about} side="right">
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: để lời giải thích đọc được bằng bàn phím */}
      <span tabIndex={0} className={styles.known}>
        {name}
      </span>
    </Tooltip>
  );
}

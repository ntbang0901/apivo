import { Tooltip } from '@/ui/Tooltip';
import styles from './HeaderName.module.css';
import { explainHeader } from './headerDocs';

/** A header name. Hovering or tabbing to a familiar header shows an explanation. */
export function HeaderName({ name }: { name: string }) {
  const about = explainHeader(name);
  if (!about) return name;
  return (
    <Tooltip content={about} side="right">
      {/* biome-ignore lint/a11y/noNoninteractiveTabindex: so the explanation can be read by keyboard */}
      <span tabIndex={0} className={styles.known}>
        {name}
      </span>
    </Tooltip>
  );
}

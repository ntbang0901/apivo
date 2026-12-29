import clsx from 'clsx';
import { ChevronRight } from 'lucide-react';
import type { SearchHit } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { useTree } from '@/state/tree';
import { ItemName, namedOr } from '@/ui/ItemName';
import { Checkbox } from '@/ui/Toggle';
import { describePlace } from '../parts/openHit';
import { titleOf } from '../parts/titles';
import styles from './Results.module.css';
import { choiceOf, isOn, type Row } from './rows';
import { choose, useSearch } from './state';

/** Clicking the checkbox does not open the result. */
function Choice(props: {
  label: string;
  checked: boolean;
  some?: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  const { label, checked, some = false, disabled = false, onChange } = props;
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: only stops events of the inner checkbox
    // biome-ignore lint/a11y/useKeyWithClickEvents: the checkbox takes keys itself
    <span className={styles.choice} onClick={(event) => event.stopPropagation()}>
      <Checkbox
        hideLabel
        label={label}
        checked={checked}
        indeterminate={some}
        disabled={disabled}
        onChange={onChange}
      />
    </span>
  );
}

interface ItemProps {
  row: Extract<Row, { type: 'item' }>;
  closed: boolean;
  skipped: Record<string, true>;
}

export function Item({ row, closed, skipped }: ItemProps) {
  const { item } = row;
  const { id, kind, path, method, unsaved, total } = item;
  const color = useTree(({ nodes }) => nodes[id]?.color ?? null);
  const replacing = useSearch((state) => state.next !== null);
  const choice = choiceOf(item, skipped);
  const name = titleOf(item);
  return (
    <>
      <ChevronRight
        size={14}
        aria-hidden
        className={clsx(styles.chevron, !closed && styles.open)}
      />
      {replacing && (
        <Choice
          label={t('Replace in {name}', { name: namedOr(name) })}
          checked={choice === 'all'}
          some={choice === 'some'}
          disabled={item.hits.every(({ secret }) => secret)}
          onChange={() => choose(row, choice === 'none')}
        />
      )}
      <ItemIcon node={{ id, kind, method, color }} />
      <span className={styles.name} title={[...path, name].map(namedOr).join(' › ')}>
        <ItemName name={name} />
        <span className={styles.path}>{path.map(namedOr).join(' › ')}</span>
      </span>
      {unsaved && <span className={styles.unsaved}>{t('unsaved')}</span>}
      <span className={styles.count}>{formatNumber(total)}</span>
    </>
  );
}

export function Hit({
  row,
  skipped,
}: {
  row: Extract<Row, { type: 'hit' }>;
  skipped: Record<string, true>;
}) {
  const { hit } = row;
  const replacing = useSearch((state) => state.next !== null);
  const where = describePlace(hit);
  return (
    <>
      {replacing && (
        <Choice
          label={t('Replace at {place}', { place: where })}
          checked={!hit.secret && isOn(row, skipped)}
          disabled={hit.secret}
          onChange={(next) => choose(row, next)}
        />
      )}
      <span className={styles.words}>
        <span className={styles.where}>{where}</span>
        {hit.secret ? (
          <span className={styles.secret}>{t('Matches in a secret field')}</span>
        ) : (
          <Excerpt hit={hit} on={isOn(row, skipped)} />
        )}
      </span>
    </>
  );
}

/** The sidebar is narrow, so only a few characters before are kept, keeping the match in view. */
const LEAD = 18;

function Excerpt({ hit: { before, text, after, next }, on }: { hit: SearchHit; on: boolean }) {
  const letters = [...before];
  const lead = letters.length > LEAD ? `…${letters.slice(-LEAD).join('')}` : before;
  const isReplaced = next !== null && on;
  return (
    <code className={styles.excerpt}>
      {lead}
      {isReplaced ? (
        <>
          <del>{text}</del>
          <ins>{next}</ins>
        </>
      ) : (
        <mark>{text}</mark>
      )}
      {after}
    </code>
  );
}

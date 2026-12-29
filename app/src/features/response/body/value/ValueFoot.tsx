import { Ellipsis } from 'lucide-react';
import { useEffect, useState } from 'react';
import { call } from '@/engine/client';
import { jsonPath } from '@/features/parts/jsonPath';
import { formatNumber, t } from '@/i18n';
import { requestOf } from '@/state/send';
import { useActiveEnvironment, useVariables } from '@/state/variables';
import { IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import type { Place } from '../text/TextPane';
import { valueWork } from '../text/textMenu';
import type { Body } from '../useBody';
import { keepInto } from './quickSave';
import styles from './value.module.css';

interface Props {
  id: string;
  body: Body;
  /** The place of the cursor, if the value there has a path. */
  place: Place | null;
  /** What can be done at the cursor, for people not using the mouse. */
  menu: (() => MenuEntry[]) | null;
  lines: number | null;
}

/** With environment variables present pick one at once, otherwise ask for a name in a dialog. */
function SaveButton({ id, work }: { id: string; work: ReturnType<typeof valueWork> }) {
  const item = requestOf(id);
  const environment = useActiveEnvironment();
  const known = useVariables(item).filter(
    ({ origin, shadowed }) => origin === 'environment' && !shadowed,
  );
  const button = (
    <button
      type="button"
      className={styles.act}
      onClick={known.length && environment ? undefined : work.saveToVariable}
    >
      {t('Save to variable')}
    </button>
  );
  if (!known.length || !environment) return button;
  const items: MenuEntry[] = [
    ...known.map((variable) => ({
      label: variable.name,
      onSelect: work.withValue(({ text }) => keepInto(item, variable, text)),
    })),
    '-',
    { label: t('Another variable…'), onSelect: work.saveToVariable },
  ];
  return (
    <Menu side="top" align="end" items={items}>
      {button}
    </Menu>
  );
}

/** Holding an arrow key only asks about where it stops. */
const MOVING = 60;

/** The pane footer: the path of the value under the cursor, actions on it, and the line count. */
export function ValueFoot({ id, body, place, menu, lines }: Props) {
  const [path, setPath] = useState<string | null>(null);
  const { view } = body.wanted;
  useEffect(() => {
    if (!place) return;
    let stale = false;
    const timer = setTimeout(() => {
      call('response.at', { view, ...place }).then(
        (found) => !stale && setPath(found?.path ? jsonPath(found.path) : null),
        () => !stale && setPath(null),
      );
    }, MOVING);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [view, place]);
  const work = place && valueWork(id, body, place);
  return (
    <div className={styles.foot} data-response-row="foot">
      {/* The path arrives a moment later, so its room is kept and buttons hold still. */}
      <span className={styles.path}>{path && place && <code>{path}</code>}</span>
      {work && (
        <>
          <button type="button" className={styles.act} onClick={work.copyPath}>
            {t('Copy path')}
          </button>
          <button type="button" className={styles.act} onClick={work.copyValue}>
            {t('Copy value')}
          </button>
          <SaveButton id={id} work={work} />
        </>
      )}
      {menu && (
        <Menu side="top" align="end" items={menu}>
          <IconButton label={t('Actions at the cursor')} icon={Ellipsis} size="sm" />
        </Menu>
      )}
      {lines !== null && (
        <span className={styles.size}>
          {t('{count} {count:line|lines}', { count: formatNumber(lines) })}
        </span>
      )}
    </div>
  );
}

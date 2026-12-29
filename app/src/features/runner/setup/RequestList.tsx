import clsx from 'clsx';
import { Folder, FolderOpen, GripVertical, ListRestart, Shuffle } from 'lucide-react';
import { useMemo, useState } from 'react';
import type { RunConfig } from '@/engine/api';
import { t } from '@/i18n';
import { kindTitle } from '@/shell/kinds';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { Badge, MethodLabel } from '@/ui/Labels';
import type { MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import { setupList } from '../aim';
import { List, stepTo } from '../List';
import { changeConfig, useRunTab } from '../tab';
import {
  type Candidate,
  candidatesIn,
  type Line,
  linesOf,
  moved,
  passedOver,
  planOf,
  toggled,
} from './plan';
import styles from './RequestList.module.css';
import { TagsMenu } from './TagsMenu';
import { useRowDrag } from './useRowDrag';

const idsOf = (line: Line) => (line.type === 'group' ? line.ids : [line.candidate.node.id]);

const isBeside = (
  { together, togetherTags }: RunConfig,
  { node, folders, tags, root }: Candidate,
) =>
  [node.id, root, ...folders.map(({ id }) => id)].some((id) => together.includes(id)) ||
  togetherTags.some((tag) => tags.includes(tag));

/** The requests that will run, in running order. */
export function RequestList({ tab }: { tab: string }) {
  const { targets, config } = useRunTab(tab);
  const nodes = useTree((state) => state.nodes);
  const candidates = useMemo(() => candidatesIn(targets, nodes), [targets, nodes]);
  const others = passedOver(targets, nodes, config);
  const plan = useMemo(() => planOf(candidates, config), [candidates, config]);
  const lines = useMemo(() => linesOf(plan, nodes), [plan, nodes]);
  const [cursor, setCursor] = useState<string | null>(null);

  const skipped = new Set(config.skip);
  const ids = plan.map(({ node }) => node.id);
  const count = ids.filter((id) => !skipped.has(id)).length;
  const pick = (some: string[], on: boolean) =>
    changeConfig(tab, { skip: toggled(config.skip, some, !on) });
  const isOn = (line: Line) => idsOf(line).some((id) => !skipped.has(id));
  const move = (some: string[], before: string | null) => {
    // Tags are hiding some requests, while the order has to be remembered for hidden ones too.
    const all = planOf(candidates, { ...config, tags: [], skipTags: [] });
    changeConfig(tab, {
      order: moved(
        all.map(({ node }) => node.id),
        some,
        before,
      ),
    });
  };
  const drag = useRowDrag(lines, idsOf, move);

  /** Moves the row up or down past another row. */
  const nudge = (line: Line, by: 1 | -1) => {
    const own = idsOf(line);
    const first = ids.indexOf(own[0] ?? '');
    const target = by < 0 ? first - 1 : first + own.length + 1;
    if (target >= 0 && target <= ids.length) move(own, ids[target] ?? null);
  };
  const onKey = (key: string, { altKey }: { altKey: boolean }) => {
    const at = lines.findIndex((line) => line.key === cursor);
    const line = lines[at];
    if (altKey && line && (key === 'ArrowUp' || key === 'ArrowDown')) {
      nudge(line, key === 'ArrowUp' ? -1 : 1);
      return true;
    }
    if (key === ' ' && line) {
      pick(idsOf(line), !isOn(line));
      return true;
    }
    if (key === 'Enter' && line?.type === 'request') {
      openItem(line.key);
      return true;
    }
    const next = altKey ? null : stepTo(lines, at, key);
    if (next) setCursor(next.key);
    return next !== null;
  };

  const menu = (line: Line): MenuEntry[] => {
    setCursor(line.key);
    const own = idsOf(line);
    const id = line.type === 'group' ? line.id : line.key;
    return [
      {
        label: t('Run only this'),
        onSelect: () => changeConfig(tab, { skip: ids.filter((one) => !own.includes(one)) }),
      },
      { label: t('Move to top'), onSelect: () => move(own, ids[0] ?? null) },
      { label: t('Move to bottom'), onSelect: () => move(own, null) },
      '-',
      {
        label: t('Run side by side with its neighbors'),
        icon: Shuffle,
        checked: config.together.includes(id),
        onSelect: () =>
          changeConfig(tab, {
            together: toggled(config.together, [id], !config.together.includes(id)),
          }),
      },
      '-',
      { label: t('Open'), icon: FolderOpen, onSelect: () => openItem(id) },
    ];
  };

  return (
    <section className={styles.pane} aria-label={t('Requests to run')}>
      <div className={styles.bar}>
        <Checkbox
          label={t('{count}/{total} {total:request|requests}', { count, total: ids.length })}
          checked={count > 0 && count === ids.length}
          indeterminate={count > 0 && count < ids.length}
          disabled={!ids.length}
          onChange={() => pick(ids, count < ids.length)}
        />
        <span className={styles.gap} />
        {config.order.length > 0 && (
          <Button
            size="sm"
            variant="ghost"
            icon={ListRestart}
            onClick={() => changeConfig(tab, { order: [] })}
          >
            {t('Back to tree order')}
          </Button>
        )}
        <TagsMenu tab={tab} candidates={candidates} />
      </div>
      {lines.length ? (
        <List
          label={t('Requests to run')}
          many
          rows={lines}
          keyOf={({ key }) => key}
          cursor={cursor}
          aim={setupList(tab)}
          describe={(line) => ({
            label:
              line.type === 'group'
                ? line.names.join(' / ')
                : `${line.candidate.node.method ?? ''} ${namedOr(line.candidate.node.name)}`,
            selected: isOn(line),
            className: clsx(
              line.type === 'group' && styles.group,
              line.type === 'request' && line.inside && styles.inside,
              !isOn(line) && styles.off,
            ),
          })}
          rowProps={drag.rowProps}
          onKey={onKey}
          onPick={(line) => setCursor(line.key)}
          onOpen={(line) => line.type === 'request' && openItem(line.key)}
          menu={menu}
          {...drag.listProps}
        >
          {(line) => (
            <>
              <GripVertical size={13} aria-hidden className={styles.grip} />
              <Checkbox
                label={t('Run {name}', {
                  name:
                    line.type === 'group'
                      ? line.names.join(' / ')
                      : namedOr(line.candidate.node.name),
                })}
                hideLabel
                skipTab
                checked={idsOf(line).every((id) => !skipped.has(id))}
                indeterminate={isOn(line) && idsOf(line).some((id) => skipped.has(id))}
                onChange={(on) => pick(idsOf(line), on)}
              />
              {line.type === 'group' ? (
                <>
                  <Folder size={14} aria-hidden className={styles.folder} />
                  <span className={styles.name}>{line.names.join(' / ')}</span>
                </>
              ) : (
                <Request candidate={line.candidate} beside={isBeside(config, line.candidate)} />
              )}
            </>
          )}
        </List>
      ) : (
        <Nothing tagged={candidates.length > 0} passed={others.length > 0} />
      )}
      {others.map(([kind, skipped]) => (
        <p key={kind} className={styles.passed}>
          {t("Skipping {count} {name} {count:item|items}: collection runs can't run them yet.", {
            count: skipped,
            name: kindTitle(kind),
          })}
        </p>
      ))}
    </section>
  );
}

/** Why the list is empty. With only other kinds of request it must not say there is nothing. */
function Nothing({ tagged, passed }: { tagged: boolean; passed: boolean }) {
  if (tagged) {
    return (
      <EmptyState title={t('No request has the chosen tags')}>
        {t('Remove some tags in the Tags menu above.')}
      </EmptyState>
    );
  }
  if (passed) {
    return (
      <EmptyState title={t('Nothing here can be run yet')}>
        {t(
          'Collection runs only handle HTTP requests for now. Open other kinds and call them one by one.',
        )}
      </EmptyState>
    );
  }
  return (
    <EmptyState title={t('No requests')}>
      {t('Add requests to the collection, then come back.')}
    </EmptyState>
  );
}

function Request({ candidate: { node }, beside }: { candidate: Candidate; beside: boolean }) {
  return (
    <>
      <MethodLabel method={node.method ?? 'GET'} short column />
      <span className={styles.name} title={node.url ?? undefined}>
        <ItemName name={node.name} />
      </span>
      {beside && (
        <Badge title={t('Run side by side with its neighbors')}>{t('side by side')}</Badge>
      )}
      {node.tags.slice(0, 3).map((tag) => (
        <span key={tag} className={styles.tag}>
          {tag}
        </span>
      ))}
    </>
  );
}

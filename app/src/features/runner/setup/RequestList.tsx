import clsx from 'clsx';
import { Folder, FolderOpen, GripVertical, ListRestart, Shuffle, Tag } from 'lucide-react';
import { useMemo, useState } from 'react';
import type { RunConfig } from '@/engine/api';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Badge, MethodLabel } from '@/ui/Labels';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import { List, stepTo } from '../List';
import { changeConfig, useRunTab } from '../tab';
import { type Candidate, candidatesIn, type Line, linesOf, moved, planOf } from './plan';
import styles from './RequestList.module.css';
import { useRowDrag } from './useRowDrag';

const idsOf = (line: Line) => (line.type === 'group' ? line.ids : [line.candidate.node.id]);

/** Bật hay tắt các mục này trong một danh sách ID. */
const toggled = (list: string[], ids: string[], on: boolean) =>
  on ? [...new Set([...list, ...ids])] : list.filter((id) => !ids.includes(id));

const isBeside = (
  { together, togetherTags }: RunConfig,
  { node, folders, tags, root }: Candidate,
) =>
  [node.id, root, ...folders.map(({ id }) => id)].some((id) => together.includes(id)) ||
  togetherTags.some((tag) => tags.includes(tag));

/** Những request sẽ chạy, theo đúng thứ tự chạy. */
export function RequestList({ tab }: { tab: string }) {
  const { targets, config } = useRunTab(tab);
  const nodes = useTree((state) => state.nodes);
  const candidates = useMemo(() => candidatesIn(targets, nodes), [targets, nodes]);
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
    // Nhãn đang giấu bớt request, mà thứ tự phải nhớ cho cả những cái bị giấu.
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

  /** Đưa dòng lên hay xuống qua một dòng khác. */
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
        label: t('Chỉ chạy mục này'),
        onSelect: () => changeConfig(tab, { skip: ids.filter((one) => !own.includes(one)) }),
      },
      { label: t('Đưa lên đầu'), onSelect: () => move(own, ids[0] ?? null) },
      { label: t('Đưa xuống cuối'), onSelect: () => move(own, null) },
      '-',
      {
        label: t('Chạy cùng lúc với mục đứng cạnh'),
        icon: Shuffle,
        checked: config.together.includes(id),
        onSelect: () =>
          changeConfig(tab, {
            together: toggled(config.together, [id], !config.together.includes(id)),
          }),
      },
      '-',
      { label: t('Mở'), icon: FolderOpen, onSelect: () => openItem(id) },
    ];
  };

  return (
    <section className={styles.pane} aria-label={t('Request sẽ chạy')}>
      <div className={styles.bar}>
        <Checkbox
          label={t('{count}/{total} request', { count, total: ids.length })}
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
            {t('Về thứ tự trong cây')}
          </Button>
        )}
        <TagsMenu tab={tab} candidates={candidates} />
      </div>
      {lines.length ? (
        <List
          label={t('Request sẽ chạy')}
          many
          rows={lines}
          keyOf={({ key }) => key}
          cursor={cursor}
          describe={(line) => ({
            label:
              line.type === 'group'
                ? line.names.join(' / ')
                : `${line.candidate.node.method ?? ''} ${line.candidate.node.name}`,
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
                label={t('Chạy {name}', {
                  name: line.type === 'group' ? line.names.join(' / ') : line.candidate.node.name,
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
        <EmptyState
          title={
            candidates.length ? t('Không request nào mang nhãn đã chọn') : t('Chưa có request nào')
          }
        >
          {candidates.length
            ? t('Bỏ bớt nhãn trong ô Nhãn ở trên.')
            : t('Thêm request vào collection rồi quay lại đây.')}
        </EmptyState>
      )}
    </section>
  );
}

function Request({ candidate: { node }, beside }: { candidate: Candidate; beside: boolean }) {
  return (
    <>
      <MethodLabel method={node.method ?? 'GET'} short column />
      <span className={styles.name} title={node.url ?? undefined}>
        {node.name}
      </span>
      {beside && <Badge title={t('Chạy cùng lúc với mục đứng cạnh')}>{t('cùng lúc')}</Badge>}
      {node.tags.slice(0, 3).map((tag) => (
        <span key={tag} className={styles.tag}>
          {tag}
        </span>
      ))}
    </>
  );
}

function TagsMenu({ tab, candidates }: { tab: string; candidates: Candidate[] }) {
  const { config } = useRunTab(tab);
  const { tags, skipTags } = config;
  const known = [...new Set([...candidates.flatMap((one) => one.tags), ...tags, ...skipTags])];
  const chosen = [...tags, ...skipTags.map((tag) => `−${tag}`)];
  const items = (): MenuEntry[] => {
    const choices = (field: 'tags' | 'skipTags', other: 'tags' | 'skipTags') =>
      known.map((tag) => ({
        label: tag,
        checked: config[field].includes(tag),
        stay: true,
        onSelect: () =>
          changeConfig(tab, {
            [field]: toggled(config[field], [tag], !config[field].includes(tag)),
            [other]: toggled(config[other], [tag], false),
          }),
      }));
    if (!known.length) {
      return [
        {
          heading: t('Chưa có nhãn nào'),
          detail: t('Thêm nhãn cho folder ở mục Tổng quan, cho request ở mục Tài liệu.'),
        },
      ];
    }
    return [
      { heading: t('Chỉ chạy nhãn') },
      ...choices('tags', 'skipTags'),
      { heading: t('Bỏ qua nhãn') },
      ...choices('skipTags', 'tags'),
      chosen.length > 0 && '-',
      chosen.length > 0 && {
        label: t('Bỏ lọc theo nhãn'),
        onSelect: () => changeConfig(tab, { tags: [], skipTags: [] }),
      },
    ];
  };
  return (
    <Menu align="end" items={items}>
      <Button size="sm" variant={chosen.length ? 'default' : 'ghost'} icon={Tag}>
        {chosen.length ? chosen.join(', ') : t('Nhãn')}
      </Button>
    </Menu>
  );
}

import { useVirtualizer } from '@tanstack/react-virtual';
import { useRef, useState } from 'react';
import type { Doc, TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { isItem } from '@/state/tree';
import { ItemName } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import styles from './ContentPreview.module.css';
import { DocSummary } from './DocSummary';
import { useLoaded } from './useLoaded';

const ROW = 26;

export interface PreviewNode extends Pick<TreeNode, 'id' | 'kind' | 'name' | 'method' | 'color'> {
  depth: number;
}

interface Props {
  /** In tree order, the outermost item first. */
  nodes: PreviewNode[];
  read: (id: string) => Promise<Doc>;
}

/** Views a branch of a tree without adding it to the workspace: selecting an item shows its content. */
export function ContentPreview({ nodes, read }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  // Opens on a request, instead of the collection's usually empty shared part.
  const first = nodes.find(({ kind }) => isItem(kind)) ?? nodes[0];
  const current = nodes.find(({ id }) => id === chosen) ?? first;
  const list = useVirtualizer({
    count: nodes.length,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 10,
  });
  const { value: doc, problem } = useLoaded(current?.id ?? null, () => read(current?.id ?? ''));
  return (
    <>
      {nodes.length > 1 && (
        <div ref={box} className={styles.nodes}>
          <ul
            aria-label={t('Inside')}
            className={styles.space}
            style={{ height: list.getTotalSize() }}
          >
            {list.getVirtualItems().map(({ index, start }) => {
              const node = nodes[index];
              return (
                node && (
                  <li key={node.id} style={{ transform: `translateY(${start}px)` }}>
                    <button
                      type="button"
                      aria-current={node.id === current?.id || undefined}
                      style={{ paddingLeft: 8 + node.depth * 14 }}
                      onClick={() => setChosen(node.id)}
                    >
                      <ItemIcon node={node} />
                      <span>
                        <ItemName name={node.name} />
                      </span>
                    </button>
                  </li>
                )
              );
            })}
          </ul>
        </div>
      )}
      <div className={styles.doc}>
        {problem && <Banner kind="error">{problem}</Banner>}
        {doc && <DocSummary doc={doc} />}
      </div>
    </>
  );
}

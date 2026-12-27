import { Braces } from 'lucide-react';
import type { ExampleNode, TreeNode } from '@/engine/api';
import { pickRequest } from '@/features/parts/PickRequest';
import { mockSnippets } from '@/features/parts/snippets';
import { t } from '@/i18n';
import { nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { StatusBadge } from '@/ui/Labels';
import { Menu } from '@/ui/Menu';
import styles from './Code.module.css';

/** Cách `pm.mock` chỉ tới một request mà đổi tên folder hay trùng tên vẫn đúng. */
const refOf = ({ name, id }: { name: string; id: string }) => `${name} #${id.slice(0, 8)}`;

const hasExamples = (node: TreeNode) => node.examples.length > 0;

async function pick(): Promise<{ request: string; example: string } | null> {
  const id = await pickRequest({
    title: t('Chọn request đã lưu'),
    description: t('Code so lời gọi với request này và trả ví dụ của nó.'),
    submitLabel: t('Chèn'),
    label: t('Request có ví dụ'),
    accepts: hasExamples,
  });
  const node = id ? nodeOf(id) : undefined;
  if (!node) return null;
  const request = refOf(node);
  if (node.examples.length === 1) return { request, example: request };
  const example = await chooseExample(node.examples);
  if (!example) return null;
  // Chưa đặt tên hay trùng tên thì chỉ ID mới nói đúng ví dụ nào.
  const isAlone = node.examples.filter(({ name }) => name === example.name).length === 1;
  const isClear = example.name && isAlone;
  return { request, example: isClear ? `${request}/${example.name}` : refOf(example) };
}

const chooseExample = (examples: ExampleNode[]): Promise<ExampleNode | undefined> =>
  openDialog<ExampleNode>((close) => (
    <Dialog title={t('Trả ví dụ nào?')} onClose={() => close()}>
      <ul className={styles.choices}>
        {examples.map((one, index) => (
          <li key={one.id}>
            <button
              type="button"
              className={styles.choice}
              data-first-focus={index === 0 || undefined}
              onClick={() => close(one)}
            >
              <StatusBadge status={one.status} />
              <span>{namedOr(one.name)}</span>
            </button>
          </li>
        ))}
      </ul>
    </Dialog>
  ));

/** Các đoạn code hay viết, chèn vào chỗ con trỏ. */
export function InsertMenu({ insert }: { insert: (code: string) => void }) {
  const match = async () => {
    const found = await pick();
    if (found) insert(mockSnippets.match(found.request, found.example));
  };
  const send = async () => {
    const found = await pick();
    if (found) insert(mockSnippets.send(found.example));
  };
  return (
    <Menu
      items={[
        { label: t('So khớp một request đã lưu…'), onSelect: () => void match() },
        { label: t('Trả một ví dụ…'), onSelect: () => void send() },
        { label: t('Đọc state'), onSelect: () => insert(mockSnippets.readState) },
        { label: t('Trả lỗi 500'), onSelect: () => insert(mockSnippets.fail()) },
        { label: t('Trả chậm 2 giây'), onSelect: () => insert(mockSnippets.slow) },
      ]}
    >
      <Button size="sm" icon={Braces}>
        {t('Chèn')}
      </Button>
    </Menu>
  );
}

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

/** How `pm.mock` points at a request so renaming folders or duplicate names still work. */
const refOf = ({ name, id }: { name: string; id: string }) => `${name} #${id.slice(0, 8)}`;

const hasExamples = (node: TreeNode) => node.examples.length > 0;

async function pick(): Promise<{ request: string; example: string } | null> {
  const id = await pickRequest({
    title: t('Choose a saved request'),
    description: t('The code matches calls against this request and answers with its example.'),
    submitLabel: t('Insert'),
    label: t('Requests with examples'),
    accepts: hasExamples,
  });
  const node = id ? nodeOf(id) : undefined;
  if (!node) return null;
  const request = refOf(node);
  if (node.examples.length === 1) return { request, example: request };
  const example = await chooseExample(node.examples);
  if (!example) return null;
  // Unnamed or duplicate names: only the ID says which example.
  const isAlone = node.examples.filter(({ name }) => name === example.name).length === 1;
  const isClear = example.name && isAlone;
  return { request, example: isClear ? `${request}/${example.name}` : refOf(example) };
}

const chooseExample = (examples: ExampleNode[]): Promise<ExampleNode | undefined> =>
  openDialog<ExampleNode>((close) => (
    <Dialog title={t('Which example?')} onClose={() => close()}>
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

/** Commonly written snippets, inserted at the cursor. */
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
        { label: t('Match a saved request…'), onSelect: () => void match() },
        { label: t('Send an example…'), onSelect: () => void send() },
        { label: t('Read state'), onSelect: () => insert(mockSnippets.readState) },
        { label: t('Answer with a 500 error'), onSelect: () => insert(mockSnippets.fail()) },
        { label: t('Answer after 2 seconds'), onSelect: () => insert(mockSnippets.slow) },
      ]}
    >
      <Button size="sm" icon={Braces}>
        {t('Insert')}
      </Button>
    </Menu>
  );
}

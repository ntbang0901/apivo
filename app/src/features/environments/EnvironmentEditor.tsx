import { Check, CircleOff } from 'lucide-react';
import { PlacedTextField } from '@/editor/place';
import type { EnvironmentDoc } from '@/engine/api';
import { EditorHead } from '@/features/parts/EditorHead';
import { VariablesEditor } from '@/features/parts/VariablesEditor';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { contributions } from '@/shell/registry';
import { editDoc, useDoc } from '@/state/docs';
import { GLOBALS, useTree } from '@/state/tree';
import { chooseEnvironment, useActiveEnvironment, useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { Checkbox } from '@/ui/Toggle';
import { ColorPicker } from './ColorPicker';
import styles from './EnvironmentEditor.module.css';
import { InheritedVariables } from './InheritedVariables';

const change = (id: string, some: Partial<EnvironmentDoc>) => editDoc<'environment'>(id, some);

/** Khung sửa một môi trường, và cả biến toàn cục vì chúng cùng một dạng file. */
export function EnvironmentEditor({ id }: { id: string }) {
  const doc = useDoc<'environment'>(id);
  const variables = useVariables(null, id === GLOBALS ? null : id);
  if (!doc) return null;
  const isGlobals = id === GLOBALS;
  return (
    <div className={styles.editor}>
      <EditorHead
        id={id}
        icon={<ItemIcon node={{ id, kind: 'environment', method: null, color: doc.color }} />}
        label={t('Tên môi trường')}
        onRename={isGlobals ? undefined : (name) => change(id, { name })}
      >
        {!isGlobals && <UseButton id={id} />}
      </EditorHead>
      <div className={styles.page}>
        {isGlobals ? (
          <p className={styles.about}>
            {t(
              'Mọi request trong workspace đều dùng được các biến này. Khi collection hoặc môi trường có biến cùng tên thì biến đó được dùng.',
            )}
          </p>
        ) : (
          <Facts id={id} doc={doc} />
        )}
        {contributions('environmentFacts').map(({ id: fact, component: Fact }) => (
          <Fact key={fact} id={id} />
        ))}
        <VariablesEditor
          scope={id}
          rows={doc.variables}
          onChange={(rows) => change(id, { variables: rows })}
          variables={variables}
        />
        {doc.extends && (
          <InheritedVariables
            from={doc.extends}
            rows={doc.variables}
            onChange={(rows) => change(id, { variables: rows })}
          />
        )}
      </div>
    </div>
  );
}

function UseButton({ id }: { id: string }) {
  const used = useActiveEnvironment() === id;
  return (
    <Button
      size="sm"
      icon={used ? CircleOff : Check}
      onClick={() => chooseEnvironment(used ? null : id)}
    >
      {used ? t('Thôi dùng') : t('Dùng môi trường này')}
    </Button>
  );
}

function Facts({ id, doc }: { id: string; doc: EnvironmentDoc }) {
  const { environments, nodes } = useTree();
  const others = environments.filter((other) => other !== id);
  return (
    <div className={styles.facts}>
      <div className={styles.fact}>
        <span className={styles.label}>{t('Màu')}</span>
        <ColorPicker value={doc.color} onChange={(color) => change(id, { color })} />
      </div>
      {(others.length > 0 || doc.extends) && (
        <div className={styles.fact}>
          <span className={styles.label}>{t('Lấy thêm biến từ')}</span>
          <Select<string | null>
            label={t('Lấy thêm biến từ')}
            value={doc.extends}
            options={[
              { value: null, label: t('Không lấy') },
              ...others.map((other) => ({ value: other, label: nodes[other]?.name ?? other })),
            ]}
            onChange={(base) => change(id, { extends: base })}
          />
        </div>
      )}
      <div className={styles.careful}>
        <Checkbox
          label={t('Môi trường thật, cần cẩn thận')}
          checked={doc.careful}
          onChange={(careful) => change(id, { careful })}
        />
        {doc.careful && (
          <>
            <Checkbox
              label={t('Hỏi lại trước khi gửi request có thể đổi dữ liệu')}
              checked={doc.confirmChanges}
              onChange={(confirmChanges) => change(id, { confirmChanges })}
            />
            <p className={styles.note}>
              {t('Chạy cả collection trong môi trường này thì luôn được hỏi lại.')}
            </p>
          </>
        )}
      </div>
      <div className={styles.description}>
        <PlacedTextField
          place="/description"
          label={t('Mô tả')}
          value={doc.description}
          placeholder={t('Ví dụ: server thử nghiệm, dữ liệu xóa mỗi đêm')}
          onChange={(description) => change(id, { description })}
        />
      </div>
    </div>
  );
}

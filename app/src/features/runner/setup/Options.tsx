import { OptionGroup as Group } from '@/features/parts/OptionGroup';
import { TagsField } from '@/features/parts/TagsField';
import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { nameOf, nodeOf, useTree } from '@/state/tree';
import { useActiveEnvironment } from '@/state/variables';
import { Select } from '@/ui/Select';
import { Field, NumberField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { LONGEST_WAIT, MOST_THREADS } from '../config';
import { changeConfig, useRunTab } from '../tab';
import { DataFile } from './DataFile';
import styles from './Options.module.css';

/** Giá trị trong ô chọn cho "theo môi trường đang bật", vì `null` và chuỗi trống đã có nghĩa khác. */
const FOLLOW = 'follow';

/** Chạy thế nào. Mọi ô đều có sẵn giá trị dùng được. */
export function Options({ id: tab }: { id: string }) {
  const { config, targets } = useRunTab(tab);
  const change = (some: Parameters<typeof changeConfig>[1]) => changeConfig(tab, some);
  const seconds = (ms: number) => (ms ? ms / 1000 : null);
  return (
    <>
      <Group title={t('Dữ liệu')}>
        <Environment tab={tab} />
        <DataFile tab={tab} />
      </Group>
      <Group title={t('Khi có request hỏng')}>
        <Choice
          label={t('Lúc đó thì')}
          value={config.stop}
          options={[
            { value: 'never', label: t('Chạy tiếp tới hết') },
            {
              value: 'onError',
              label: t('Dừng khi không gửi được'),
              description: t('Hoặc khi script lỗi. Phép kiểm tra hỏng thì vẫn chạy tiếp.'),
            },
            { value: 'onFailure', label: t('Dừng ở chỗ hỏng đầu tiên') },
          ]}
          onChange={(stop) => change({ stop })}
        />
        <div className={styles.pair}>
          <NumberField
            label={t('Gửi lại')}
            value={config.retryTimes || null}
            placeholder={t('Không')}
            max={1000}
            unit={t('lần')}
            onChange={(times) => change({ retryTimes: times ?? 0 })}
          />
          <NumberField
            label={t('Cách nhau')}
            value={config.retryWaitMs || null}
            placeholder="0"
            max={LONGEST_WAIT}
            unit="ms"
            onChange={(wait) => change({ retryWaitMs: wait ?? 0 })}
          />
        </div>
        {config.retryTimes > 0 && (
          <>
            <p className={styles.hint}>
              {t('Gửi lại tới khi mọi phép kiểm tra đạt, để chờ một việc chạy nền xong.')}
            </p>
            <Checkbox
              label={t('Mã từ 400 trở lên cũng là hỏng')}
              checked={config.retryOnErrorStatus}
              onChange={(retryOnErrorStatus) => change({ retryOnErrorStatus })}
            />
          </>
        )}
      </Group>
      <Group title={t('Nhịp chạy')}>
        <div className={styles.pair}>
          <NumberField
            label={t('Nghỉ giữa hai request')}
            value={config.delayMs || null}
            placeholder="0"
            max={LONGEST_WAIT}
            unit="ms"
            onChange={(delay) => change({ delayMs: delay ?? 0 })}
          />
          <NumberField
            label={t('Tối đa cho cả lần chạy')}
            value={seconds(config.timeoutMs)}
            placeholder={t('Không giới hạn')}
            max={86_400}
            unit="s"
            onChange={(limit) => change({ timeoutMs: (limit ?? 0) * 1000 })}
          />
        </div>
        <NumberField
          label={t('Số vòng chạy cùng lúc')}
          value={config.threads}
          min={1}
          max={MOST_THREADS}
          hint={
            config.threads > 1
              ? t('Mỗi vòng dùng một bản biến riêng, không thấy vòng khác sửa gì.')
              : undefined
          }
          onChange={(threads) => change({ threads: threads ?? 1 })}
        />
        {config.threads > 1 && (
          <Field id="run-together" label={t('Nhãn của request chạy cùng lúc trong một vòng')}>
            <TagsField
              tags={config.togetherTags}
              onChange={(togetherTags) => change({ togetherTags })}
              className={styles.tags}
            />
          </Field>
        )}
      </Group>
      <Group title={t('Cookie và biến')}>
        <Choice
          label={t('Cookie')}
          value={config.cookies}
          options={[
            { value: 'shared', label: t('Dùng chung với các request khác') },
            { value: 'own', label: t('Bắt đầu với kho trống') },
          ]}
          onChange={(cookies) => change({ cookies })}
        />
        {config.threads > 1 && (
          <Checkbox
            label={t('Các vòng chạy cùng lúc dùng chung cookie')}
            checked={config.threadsShareCookies}
            onChange={(threadsShareCookies) => change({ threadsShareCookies })}
          />
        )}
        <Checkbox
          label={t('Giữ những gì script đổi trong biến')}
          checked={config.keepVariables}
          onChange={(keepVariables) => change({ keepVariables })}
        />
        {config.threads > 1 && config.keepVariables && (
          <p className={styles.hint}>
            {t(
              'Nhiều vòng cùng lúc thì chỉ giữ biến của vòng cuối đã xong, và bấm Dừng giữa chừng thì không giữ gì của collection đang chạy.',
            )}
          </p>
        )}
      </Group>
      <Group title={t('Giữ kết quả')}>
        <Choice
          label={t('Body của response')}
          value={config.bodies}
          options={[
            { value: 'all', label: t('Giữ tất cả') },
            { value: 'failed', label: t('Chỉ giữ của request hỏng') },
            {
              value: 'none',
              label: t('Không giữ'),
              description: t('Nhẹ nhất, dành cho lần chạy rất lớn.'),
            },
          ]}
          onChange={(bodies) => change({ bodies })}
        />
      </Group>
      {contributions('runOptions').map(({ id, component: Part }) => (
        <Part key={id} targets={targets} config={config} onChange={change} />
      ))}
    </>
  );
}

export function Choice<T extends string>(props: Parameters<typeof Select<T>>[0]) {
  const id = `run-${props.label}`;
  return (
    <Field id={id} label={props.label}>
      <Select id={id} {...props} />
    </Field>
  );
}

function Environment({ tab }: { tab: string }) {
  const { config } = useRunTab(tab);
  const active = useActiveEnvironment();
  const environments = useTree((state) => state.environments);
  const nameFor = (id: string | null) => {
    const node = nodeOf(id);
    return node ? nameOf(node) : t('Không dùng môi trường nào');
  };
  const { environment } = config;
  return (
    <Choice
      label={t('Môi trường§một cái')}
      value={environment ?? FOLLOW}
      options={[
        {
          value: FOLLOW,
          label: active
            ? t('Đang bật: {name}', { name: nameFor(active) })
            : t('Theo app, đang chưa bật cái nào'),
          description: t('Đổi môi trường của app thì lần chạy sau đổi theo.'),
        },
        { value: '', label: nameFor(null) },
        ...environments.map((id) => ({ value: id, label: nameFor(id) })),
        ...(environment && !nodeOf(environment)
          ? [{ value: environment, label: t('Môi trường đã bị xóa') }]
          : []),
      ]}
      onChange={(chosen) => changeConfig(tab, { environment: chosen === FOLLOW ? null : chosen })}
    />
  );
}

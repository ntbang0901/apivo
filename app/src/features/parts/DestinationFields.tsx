import type { Places } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { PlacePicker, TO_BE_MADE } from '@/shell/PlacePicker';
import { useSession } from '@/state/session';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Spinner } from '@/ui/Spinner';
import { Field } from '@/ui/TextField';
import styles from './DestinationFields.module.css';

/** Nơi sẽ đặt một phần tử vào, có thể ở workspace khác. */
export interface Destination {
  /** Thư mục của workspace nhận. */
  path: string | null;
  parent: string | null;
  /** Tên của collection sẽ được tạo ở workspace khác. */
  made: string | null;
}

/** Phần chỗ đặt trong lời gọi tới phần ruột. */
export function placeOf({ parent, made }: Destination) {
  if (parent === TO_BE_MADE) return made ? { newCollection: made } : {};
  return parent ? { place: { parent } } : {};
}

/** Cửa sổ khác có thể vừa tạo thêm workspace, nên đọc lại trước khi cho chọn. */
export async function refreshWorkspaces(): Promise<void> {
  const recent = await call('workspace.recent').catch(() => null);
  if (recent) useSession.setState({ recent });
}

interface Props {
  value: Destination;
  onChange: (value: Destination) => void;
  /** Collection và môi trường đứng ở cấp ngoài cùng, nên chỉ cần chọn workspace. */
  isRoot: boolean;
  /** Bỏ workspace đang mở ra khỏi danh sách. */
  hideHere?: boolean;
  /** Các chỗ đặt được ở workspace khác. `null` khi chưa đọc xong. */
  places: Places | null;
  problem: string | null;
  /** Những phần tử không chọn được làm chỗ đặt. */
  without?: string[];
}

/** Chọn workspace, rồi chọn collection hoặc folder trong đó. */
export function DestinationFields({
  value,
  onChange,
  isRoot,
  hideHere = false,
  places,
  problem,
  without = [],
}: Props) {
  const { workspace, recent } = useSession();
  const { path, parent, made } = value;
  const isHere = path === workspace?.path;
  const others = recent.filter(({ id }) => id !== workspace?.id);
  const choose = (parent: string) => onChange({ ...value, parent });
  if (hideHere && !others.length) {
    return (
      <Banner>
        {t('Chưa có workspace nào khác. Tạo hoặc mở thêm một workspace rồi quay lại đây.')}
      </Banner>
    );
  }
  return (
    <>
      <Field id="destination-workspace" label={t('Workspace')}>
        <Select
          id="destination-workspace"
          label={t('Workspace')}
          value={path}
          options={[
            ...(hideHere || !workspace
              ? []
              : [
                  {
                    value: workspace.path,
                    label: t('{name} (đang mở)', { name: workspace.name }),
                  },
                ]),
            ...others.map((one) => ({ value: one.path, label: one.name, description: one.path })),
          ]}
          onChange={(path) => onChange({ path, parent: null, made: null })}
        />
      </Field>
      {problem && <Banner kind="error">{problem}</Banner>}
      {!isRoot && isHere && (
        <PlacePicker label={t('Nơi đặt')} value={parent} onChange={choose} without={without} />
      )}
      {!isRoot && !isHere && places && (
        <PlacePicker
          label={t('Nơi đặt')}
          value={parent}
          onChange={choose}
          elsewhere={{
            places,
            made,
            onMake: (made) => onChange({ ...value, made, parent: TO_BE_MADE }),
          }}
        />
      )}
      {!isRoot && !isHere && !places && !problem && (
        <div className={styles.waiting}>
          <Spinner />
        </div>
      )}
    </>
  );
}

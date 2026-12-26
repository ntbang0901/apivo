import { Tag } from 'lucide-react';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { changeConfig, useRunTab } from '../tab';
import { type Candidate, toggled } from './plan';

/** Chọn nhãn được chạy và nhãn bỏ qua. */
export function TagsMenu({ tab, candidates }: { tab: string; candidates: Candidate[] }) {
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

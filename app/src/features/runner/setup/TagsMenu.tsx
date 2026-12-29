import { Tag } from 'lucide-react';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { changeConfig, useRunTab } from '../tab';
import { type Candidate, toggled } from './plan';

/** Chooses the tags to run and the tags to skip. */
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
          heading: t('No tags yet'),
          detail: t('Add tags to folders under Overview and to requests under Docs.'),
        },
      ];
    }
    return [
      { heading: t('Run only tags') },
      ...choices('tags', 'skipTags'),
      { heading: t('Skip tags') },
      ...choices('skipTags', 'tags'),
      chosen.length > 0 && '-',
      chosen.length > 0 && {
        label: t('Clear tag filter'),
        onSelect: () => changeConfig(tab, { tags: [], skipTags: [] }),
      },
    ];
  };
  return (
    <Menu align="end" items={items}>
      <Button size="sm" variant={chosen.length ? 'default' : 'ghost'} icon={Tag}>
        {chosen.length ? chosen.join(', ') : t('Tags')}
      </Button>
    </Menu>
  );
}

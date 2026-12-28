import { BookmarkPlus, FlaskConical, GitCompare } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { EXAMPLE, ownerOf } from '@/state/examples';
import { useSends } from '@/state/send';
import { activeItem, useTabs } from '@/state/tabs';
import { BaselineTool } from './compare/BaselineTool';
import { CompareLabel, CompareTab, compareName } from './compare/CompareTab';
import { exampleCompare, responseCompare, sendsCompare } from './compare/menus';
import { COMPARE, openCompare } from './compare/sides';
import { ExampleLabel, ExampleTab } from './ExampleTab';
import { exampleEntries, requestEntries, responseEntries } from './menus';
import { exampleName } from './names';
import { isInExample, openInExample } from './places';
import { SavedNotice } from './SavedNotice';
import { SaveTool } from './SaveTool';
import { saveAsExample } from './save';
import { ShowExample, ShownNotice, shownExample } from './show';
import { vietnamese } from './vietnamese';
import { createExample, tryExample } from './work';

const activeRequest = () => {
  const id = activeItem();
  return id && docOf(id)?.doc.kind === 'request' ? id : null;
};

/** Request đang mở có một response vừa nhận, chứ không phải đang xem một ví dụ. */
const savable = () => {
  const id = activeRequest();
  return id && useSends.getState().reports[id]?.response && !shownExample(id) ? id : null;
};

const activeExample = () => {
  const { active } = useTabs.getState();
  return active?.type === EXAMPLE ? active.id : null;
};

export const examples: Feature = {
  id: 'examples',
  vietnamese,
  tabs: [
    { type: COMPARE, component: CompareTab, label: CompareLabel, name: compareName },
    {
      type: EXAMPLE,
      component: ExampleTab,
      label: ExampleLabel,
      name: exampleName,
    },
  ],
  commands: [
    {
      id: 'example.save',
      title: () => t('Save response as example'),
      shortcut: 'Mod+Shift+E',
      icon: BookmarkPlus,
      enabled: () => savable() !== null,
      menu: ['request', 130],
      run: () => {
        const id = savable();
        if (id) void saveAsExample(id);
      },
    },
    {
      id: 'response.compare',
      title: () => t('Compare response with…'),
      icon: GitCompare,
      enabled: () => savable() !== null,
      menu: ['request', 132],
      run: () => {
        const id = savable();
        if (id) openCompare(id, { left: null, right: { type: 'shown' } });
      },
    },
    {
      id: 'example.new',
      title: () => t('Add an empty example to this request'),
      icon: BookmarkPlus,
      enabled: () => activeRequest() !== null,
      menu: ['request', 135],
      run: () => {
        const id = activeRequest();
        if (id) void createExample(id);
      },
    },
    {
      id: 'example.try',
      title: () => t('Try the open example'),
      icon: FlaskConical,
      enabled: () => activeExample() !== null,
      menu: ['request', 140],
      run: () => {
        const id = activeExample();
        const request = id && ownerOf(id);
        if (request) void tryExample(request, id);
      },
    },
  ],
  itemMenus: [{ id: 'examples', order: 20, entries: requestEntries }],
  exampleMenus: [
    { id: 'work', order: 10, entries: exampleEntries },
    { id: 'compare', order: 20, entries: exampleCompare },
  ],
  sendMenus: [{ id: 'compare', order: 10, entries: sendsCompare }],
  responseMenus: [
    {
      id: 'examples',
      order: 20,
      entries: (id, report) => [...responseEntries(id, report), ...responseCompare(id, report)],
    },
  ],
  responseTools: [
    { id: 'baseline', order: 20, side: 'left', component: BaselineTool },
    { id: 'saveExample', order: 5, component: SaveTool },
  ],
  responseNotices: [
    { id: 'savedExample', order: 20, component: SavedNotice },
    { id: 'shownExample', order: 20, component: ShownNotice },
  ],
  emptyResponses: [{ id: 'showExample', order: 10, component: ShowExample }],
  partEditors: [{ id: 'example', holds: isInExample, open: openInExample }],
};

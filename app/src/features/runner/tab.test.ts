import { expect, it } from 'vitest';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { blankConfig } from './config';
import { changeTab, stateOf } from './tab';

it('run settings not saved yet follow a renamed scenario, and only that one', () => {
  const engine = fakeEngine();
  fillWorld([]);
  const mocks = [
    { url: '{{base}}', mock: 'm1', scenario: 'slow' },
    { url: '{{pay}}', mock: 'm2', scenario: 'slow' },
    { url: '{{mail}}', mock: 'm1', scenario: '' },
  ];
  changeTab('shop', { config: blankConfig({ mocks }) });
  engine.emit({ type: 'scenarioRenamed', mock: 'm1', from: 'slow', to: 'late' });
  expect(stateOf('shop').config.mocks.map((one) => one.scenario)).toEqual(['late', 'slow', '']);
});

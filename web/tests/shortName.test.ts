import { expect, test } from 'vitest';
import { shortName } from '../src/lib/shortName';

test('a name in two letters', () => {
  const short = Object.fromEntries(['DeepSeek', 'OpenAI', 'Claude', 'ChatGPT', 'my gateway', '自定义网关', 'Z', '😀 …', ''].map((name) => [name, shortName(name)]));
  expect(short).toEqual({ DeepSeek: 'DS', OpenAI: 'OA', Claude: 'Cl', ChatGPT: 'CG', 'my gateway': 'my', 自定义网关: '自', Z: 'Z', '😀 …': '?', '': '?' });
});

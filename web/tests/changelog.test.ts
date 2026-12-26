import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';
import { version } from '../package.json';
import { inLanguage, sectionOf } from '../src/lib/changelog';

const log = '# 变更记录\n\n## [Unreleased]\n\n## [1.1.0] - 2027-01-02\n\n*An English summary is at the end.*\n\n### 看板\n\n- 新的\n\n### English summary\n\n- New\n\n## [1.0.0] - 2026-12-26\n\n- 旧的\n';

test('takes the section of one version, in one language', () => {
  const notes = sectionOf(log, '1.1.0');
  expect(inLanguage(notes, 'zh-CN')).toBe('### 看板\n\n- 新的');
  expect(inLanguage(notes, 'de')).toBe('- New');
  // Without a summary there is only one text for everybody.
  expect(inLanguage(sectionOf(log, '1.0.0'), 'en')).toBe('- 旧的');
  expect(sectionOf(log, '1.1')).toBe('');
});

test('the change log says what this version brought, in both languages', () => {
  const notes = sectionOf(readFileSync(join(import.meta.dirname, '../../docs/CHANGELOG.md'), 'utf8'), version);
  expect(inLanguage(notes, 'zh-CN')).toMatch(/[\u4e00-\u9fff]/);
  expect(inLanguage(notes, 'zh-CN')).not.toContain('English summary');
  expect(inLanguage(notes, 'en')).not.toMatch(/[\u4e00-\u9fff]/);
});

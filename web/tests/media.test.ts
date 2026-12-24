import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, it } from 'vitest';
import { formatOf } from '../src/lib/formats';

it('hands exactly the sounds and films it knows to the system', () => {
  const rules = readFileSync(join(import.meta.dirname, '../../crates/domain/src/media.rs'), 'utf8');
  const allowed = [...rules.match(/ENDINGS[^=]*= &\[([^\]]*)\]/)![1]!.matchAll(/"(\w+)"/g)].map((found) => found[1]!);
  expect(allowed.length).toBeGreaterThan(10);
  for (const ending of allowed) expect(formatOf(`x.${ending}`), ending).toMatch(/^(audio|video)$/);
  const formats = readFileSync(join(import.meta.dirname, '../src/lib/formats.ts'), 'utf8');
  const known = [...formats.matchAll(/^ {2}(\w+): \['(?:audio|video)'/gm)].map((found) => found[1]!);
  expect([...known].sort()).toEqual([...allowed].sort());
});

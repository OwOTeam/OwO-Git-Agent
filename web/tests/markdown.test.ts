import { describe, expect, it } from 'vitest';
import { readBlocks } from '../src/lib/markdown';

describe('Markdown task lists', () => {
  it('marks individual tasks, leaving ordinary bullets alone', () => {
    const items = readBlocks('- Plain\n- [x] Done\n- [ ] Open\n', 'wiki').map(({ html }) => html);
    expect(items).toHaveLength(3);
    expect(items[0]).toContain('<li>Plain</li>');
    expect(items[1]).toContain('<li data-task>☑ Done</li>');
    expect(items[2]).toContain('<li data-task>☐ Open</li>');
  });

  it('does not mark a parent or interpret a literal check mark as a task', () => {
    const html = readBlocks('- ☑ Parent\n  - [x] **Nested**\n')[0]!.html;
    expect(html).toContain('<li>☑ Parent');
    expect(html).toContain('<li data-task>☑ <strong>Nested</strong></li>');
  });
});

import type { Question } from '../logic/shell';
import { useKit } from '../parts/kit';

/** What would happen, in lists with a heading each. */
export function Groups({ groups }: { groups: NonNullable<Question['groups']> }) {
  const { names } = useKit();
  if (!groups.length) return null;
  return (
    <div className="effects">
      {groups.map(({ title, items }) => (
        <section key={title}>
          <h3 data-copyable>{title}</h3>
          {/* Long lists scroll, and only what has the focus scrolls with the keyboard. */}
          <ul className={names.mono} tabIndex={0} aria-label={title}>
            {items.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

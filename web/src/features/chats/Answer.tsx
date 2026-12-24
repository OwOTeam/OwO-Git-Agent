import { part } from '../../parts/part';

/** What a model wrote, with headings, lists and code instead of signs. */
// Reading Markdown takes two libraries. Nobody needs them before an answer.
export const Answer = part(
  async () => {
    const { Prose } = await import('../preview/Prose');
    return {
      default: ({ text }: { text: string }) => (
        <div className="answer">
          <Prose text={text} />
        </div>
      ),
    };
  },
  ({ text }) => <p className="answer-plain">{text}</p>,
);

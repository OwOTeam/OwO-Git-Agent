interface Props {
  /** Left out where the words beside it say everything. */
  label?: string;
  all: number;
  parts: { id: string; value: number }[];
}

/**
 * One bar for the whole, divided into its parts. The words are next to it. Each
 * feature gives its parts their colour: `[data-of='…'] { --kind: … }`.
 */
export function Strip({ label, all, parts }: Props) {
  return (
    <div className="strip" role={label && 'img'} aria-label={label} aria-hidden={label ? undefined : true}>
      {parts.map(({ id, value }) => (
        <span key={id} data-of={id} style={{ width: `${(value / all) * 100}%` }} />
      ))}
    </div>
  );
}

/** The colour of a part, next to its name. */
export const Key = ({ of }: { of: string }) => <i className="strip-key" data-of={of} aria-hidden />;

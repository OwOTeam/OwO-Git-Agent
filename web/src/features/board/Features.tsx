/** What a conversation is about, from the labels of its cards. */
export function Features({ names }: { names: string[] }) {
  if (!names.length) return null;
  return (
    <span className="card-labels">
      {names.map((name) => (
        <span key={name} className="card-label">
          <span>{name}</span>
        </span>
      ))}
    </span>
  );
}

import { toApiError } from '../../api/client';
import { useI18n } from '../../i18n';
import { measure, useAddress, useFrom } from '../../logic/content';
import { NoFind } from '../../logic/find';
import { useKit } from '../../parts/kit';
import { Compare, type Sight } from './Compare';
import type { PreviewProps } from './FileContent';

/** Photos, icons and drawings. */
export default function Picture({ file, before, after }: PreviewProps) {
  const { Loading, Problem } = useKit();
  const { size } = useI18n();
  const addresses = { before: useAddress(before), after: useAddress(after) };
  const measured = useFrom([before, after], async () => {
    const [one, two] = await Promise.all([before, after].map((blob) => blob && measure(blob)));
    return { before: one, after: two };
  });
  if (measured.error) return <Problem error={toApiError(measured.error)} />;
  const sight = (side: 'before' | 'after', blob: Blob | null): Sight | null => {
    const found = measured.data?.[side];
    const address = addresses[side];
    if (!blob || !found || !address) return null;
    return { ...found, address, source: blob, facts: `${found.width} × ${found.height} · ${size(blob.size)}` };
  };
  const [one, two] = [sight('before', before), sight('after', after)];
  if ((before && !one) || (after && !two)) return <Loading />;
  return (
    <>
      <NoFind />
      <Compare name={file.path} before={one} after={two} />
    </>
  );
}

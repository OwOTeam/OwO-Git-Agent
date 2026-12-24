import { toApiError, ApiError } from '../../api/client';
import { useI18n } from '../../i18n';
import { useAddress, useFrom } from '../../logic/content';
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
    return { ...found, address, facts: `${found.width} × ${found.height} · ${size(blob.size)}` };
  };
  const [one, two] = [sight('before', before), sight('after', after)];
  if ((before && !one) || (after && !two)) return <Loading />;
  return <Compare name={file.path} before={one} after={two} />;
}

export async function measure(blob: Blob): Promise<{ width: number; height: number }> {
  const address = URL.createObjectURL(blob);
  try {
    const image = new Image();
    image.src = address;
    await image.decode().catch(() => {
      throw new ApiError('preview_failed');
    });
    // A drawing without a size of its own is shown at a common one.
    return { width: image.naturalWidth || 300, height: image.naturalHeight || 150 };
  } finally {
    URL.revokeObjectURL(address);
  }
}

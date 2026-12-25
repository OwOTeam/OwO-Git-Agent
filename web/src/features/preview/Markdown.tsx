import { useMemo } from 'react';
import { alignBlocks } from '../../lib/blocks';
import { readBlocks, resolvePath } from '../../lib/markdown';
import { readFile, useFrom, type Place } from '../../logic/content';
import { useOnlinePictures } from '../../logic/onlinePictures';
import { useKit } from '../../parts/kit';
import { BlockPage, type LoadPicture } from './Blocks';
import type { PreviewProps } from './FileContent';

/** Written text as it is meant to be read, with what changed in it. */
export default function Markdown({ project, file, heading, before, after }: PreviewProps) {
  const { Loading, Problem } = useKit();
  const read = useFrom([before, after], async () => {
    const [one, two] = await Promise.all([before, after].map(async (blob) => (blob ? readBlocks(await blob.text(), 'file', true) : [])));
    return alignBlocks(one!, two!);
  });
  const online = useOnlinePictures();
  // Pictures of the project, as they were in each version.
  const pictures = useMemo(() => {
    const from = (place: Place | null): LoadPicture => async (address) => {
      if (!place) return null;
      // In an archive, the picture is in there as well.
      const path = resolvePath(place.entry ?? place.path, address);
      return path ? readFile(project, place.entry ? { ...place, entry: path } : { ...place, path }) : null;
    };
    return { before: from(file.before), after: from(file.after), online, figures: true };
  }, [file.before?.commit, file.after?.commit, file.path, file.version, project, online]);
  if (read.error) return <Problem error={read.error} />;
  if (!read.data) return <Loading />;
  return <BlockPage rows={read.data} both={Boolean(before && after)} pictures={pictures} heading={heading} />;
}

import type { Page } from '@playwright/test';

export const SIZE = { width: 1360, height: 860 };
export const FPS = 30;
const LIMIT = 900_000;

interface EncodedFrame {
  time: number;
  key: boolean;
  bytes: string;
}

const hex = (value: string) => Buffer.from(value, 'hex');

function uint(value: number, width?: number) {
  const size = width ?? Math.max(1, Math.ceil(Math.log2(value + 1) / 8));
  const result = Buffer.alloc(size);
  result.writeUIntBE(value, 0, size);
  return result;
}

function element(id: string, ...parts: Buffer[]) {
  const length = parts.reduce((total, part) => total + part.length, 0);
  // All-ones is reserved for an unknown size.
  const width = Math.ceil(Math.log2(length + 2) / 7);
  return Buffer.concat([hex(id), uint(2 ** (7 * width) + length, width), ...parts]);
}

/** One short, seekable WebM segment, with one VP8 track and no audio. */
function webm(frames: EncodedFrame[], duration: number) {
  const header = element('1a45dfa3',
    element('4286', uint(1)), element('42f7', uint(1)), // EBML version
    element('42f2', uint(4)), element('42f3', uint(8)), // Maximum ID and size widths
    element('4282', Buffer.from('webm')), element('4287', uint(2)), element('4285', uint(2)),
  );
  const milliseconds = Buffer.alloc(8);
  milliseconds.writeDoubleBE(duration);
  const info = element('1549a966',
    element('2ad7b1', uint(1_000_000)), element('4489', milliseconds),
    element('4d80', Buffer.from('OwO! Git Agent')), element('5741', Buffer.from('OwO! Git Agent')),
  );
  const tracks = element('1654ae6b', element('ae',
    element('d7', uint(1)), element('73c5', uint(1)), element('83', uint(1)), // Video track 1
    element('86', Buffer.from('V_VP8')), element('23e383', uint(Math.round(1e9 / FPS))),
    element('e0', element('b0', uint(SIZE.width)), element('ba', uint(SIZE.height))),
  ));
  // With a single cluster, zero is the first keyframe and the loop can seek back to it.
  const cluster = element('1f43b675', element('e7', uint(0)), ...frames.map(({ time, key, bytes }) => {
    const flags = Buffer.from([0x81, 0, 0, key ? 0x80 : 0]);
    flags.writeInt16BE(Math.round(time / 1_000), 1);
    return element('a3', flags, Buffer.from(bytes, 'base64'));
  }));
  const seek = (id: string, offset: number) =>
    element('114d9b74', element('4dbb', element('53ab', hex(id)), element('53ac', uint(offset, 4))));
  const start = seek('1c53bb6b', 0).length + info.length + tracks.length;
  const cues = element('1c53bb6b', element('bb', element('b3', uint(0)),
    element('b7', element('f7', uint(1)), element('f1', uint(start))),
  ));
  return Buffer.concat([header, element('18538067', seek('1c53bb6b', start + cluster.length), info, tracks, cluster, cues)]);
}

/** Encode the real screenshots offline so machine load cannot change the playback frame rate. */
export async function encodeWebm(page: Page, timeline: string[]) {
  const images = [...new Set(timeline)];
  const index = new Map(images.map((image, at) => [image, at]));
  const order = timeline.map((image) => index.get(image)!);
  const duration = timeline.length * 1_000 / FPS;
  if (duration < 6_000 || duration > 10_000) throw new Error(`Unexpected clip duration: ${duration} ms`);

  for (const bitrate of [850_000, 660_000, 480_000]) {
    const frames = await page.evaluate(async ({ images, order, size, fps, bitrate }) => {
      if (!globalThis.VideoEncoder) throw new Error('The local Chromium must support WebCodecs VideoEncoder');
      const config: VideoEncoderConfig = {
        codec: 'vp8', ...size, framerate: fps, bitrate, bitrateMode: 'variable',
        hardwareAcceleration: 'prefer-software', latencyMode: 'quality',
      };
      if (!(await VideoEncoder.isConfigSupported(config)).supported) throw new Error('WebCodecs cannot encode VP8');

      const { width, height } = size;
      const canvas = new OffscreenCanvas(width, height);
      const pen = canvas.getContext('2d', { alpha: false })!;
      const output: EncodedFrame[] = [];
      let failure: DOMException | undefined;
      const encoder = new VideoEncoder({
        output(chunk) {
          const bytes = new Uint8Array(chunk.byteLength);
          chunk.copyTo(bytes);
          let binary = '';
          for (let at = 0; at < bytes.length; at += 8192) {
            binary += String.fromCharCode(...bytes.subarray(at, at + 8192));
          }
          output.push({ time: chunk.timestamp, key: chunk.type === 'key', bytes: btoa(binary) });
        },
        error(error) { failure = error; },
      });
      const timeOf = (at: number) => Math.round(at * 1e6 / fps);
      try {
        encoder.configure(config);
        let last = -1;
        for (const [at, picture] of order.entries()) {
          if (failure) throw failure;
          if (picture !== last) {
            const source = images[picture]!;
            const bytes = Uint8Array.from(atob(source.slice(source.indexOf(',') + 1)), (letter) => letter.charCodeAt(0));
            const image = await createImageBitmap(new Blob([bytes]));
            if (image.width !== width || image.height !== height) {
              const dimensions = `${image.width}×${image.height}`;
              image.close();
              throw new Error(`Wrong frame size: ${dimensions}`);
            }
            pen.drawImage(image, 0, 0);
            image.close();
            last = picture;
          }
          // Bound the queue: four Playwright workers can be encoding at once.
          if (encoder.encodeQueueSize > 8) await encoder.flush();
          const time = timeOf(at);
          const frame = new VideoFrame(canvas, { timestamp: time, duration: timeOf(at + 1) - time });
          encoder.encode(frame, { keyFrame: at === 0 });
          frame.close();
        }
        await encoder.flush();
        if (failure) throw failure;
        return output;
      } finally {
        if (encoder.state !== 'closed') encoder.close();
      }
    }, { images, order, size: SIZE, fps: FPS, bitrate });
    if (!frames[0]?.key || frames.length !== timeline.length ||
      frames.some(({ time }, at) => time !== Math.round(at * 1e6 / FPS))) {
      throw new Error(`Lost or reordered WebCodecs frames (${frames.length}/${timeline.length})`);
    }
    const result = webm(frames, duration);
    if (result.length <= LIMIT) {
      await verifyWebm(page, result, duration);
      return result;
    }
  }
  throw new Error(`WebM exceeds ${LIMIT} bytes at all three bitrates`);
}

/** Check the muxed file in Chromium's player before publishing it. */
async function verifyWebm(page: Page, file: Buffer, ms: number) {
  await page.evaluate(async ({ payload, width, height, ms }) => {
    const bytes = Uint8Array.from(atob(payload), (letter) => letter.charCodeAt(0));
    const url = URL.createObjectURL(new Blob([bytes], { type: 'video/webm' }));
    const player = document.createElement('video');
    player.preload = 'auto';
    const wait = (event: string) => new Promise<void>((done, fail) => {
      const deadline = AbortSignal.timeout(8_000);
      const listeners = new AbortController();
      const finish = (error?: Error) => {
        listeners.abort();
        if (error) fail(error);
        else done();
      };
      const { signal } = listeners;
      deadline.addEventListener('abort', () => finish(new Error(`WebM did not emit ${event}`)), { signal });
      player.addEventListener('error', () => finish(new Error(player.error?.message || 'WebM playback failed')), { signal });
      player.addEventListener(event, () => finish(), { signal });
    });
    try {
      const loaded = wait('loadeddata');
      player.src = url;
      await loaded;
      if (player.videoWidth !== width || player.videoHeight !== height || !(Math.abs(player.duration * 1_000 - ms) < 40)) {
        throw new Error(`Unexpected WebM metadata: ${player.videoWidth}×${player.videoHeight}, ${player.duration}s`);
      }
      // Seek to the last hold and then back to the first frame, as a loop does.
      for (const time of [player.duration - 0.5, 0]) {
        const sought = wait('seeked');
        player.currentTime = time;
        await sought;
      }
    } finally {
      player.removeAttribute('src');
      player.load();
      URL.revokeObjectURL(url);
    }
  }, { payload: file.toString('base64'), ...SIZE, ms });
}

/** Reuse the exact final frame, rather than taking the cover after more UI updates. */
export async function encodeWebp(page: Page, image: string) {
  const url = await page.evaluate(async (source) => {
    const bytes = Uint8Array.from(atob(source.slice(source.indexOf(',') + 1)), (letter) => letter.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes]));
    const canvas = document.createElement('canvas');
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    canvas.getContext('2d', { alpha: false })!.drawImage(bitmap, 0, 0);
    bitmap.close();
    for (const quality of [0.78, 0.74, 0.70, 0.66]) {
      const result = canvas.toDataURL('image/webp', quality);
      if (result.length <= 80_000 * 4 / 3 || quality === 0.66) return result;
    }
    throw new Error('Could not encode WebP');
  }, image);
  if (!url.startsWith('data:image/webp;base64,')) throw new Error('Chromium did not encode WebP');
  return Buffer.from(url.slice(url.indexOf(',') + 1), 'base64');
}

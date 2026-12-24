import { GlobalWorkerOptions, PDFWorker, getDocument, type PDFDocumentProxy } from 'pdfjs-dist';
import worker from 'pdfjs-dist/build/pdf.worker.min.mjs?url';
import { ApiError } from '../api/client';

GlobalWorkerOptions.workerSrc = worker;

/** One for all documents. Otherwise each version would load and start its own. */
let shared: PDFWorker | undefined;

/** More pages than this are shown, but not searched for changes. */
export const MOST_COMPARED = 200;

export async function openPdf(blob: Blob): Promise<PDFDocumentProxy> {
  const folder = new URL('pdf/', document.baseURI).href;
  const data = await blob.arrayBuffer();
  if (!shared || shared.destroyed) shared = new PDFWorker();
  const loading = getDocument({
    data,
    worker: shared,
    // Pages are drawn here, so that equal pages have equal pixels.
    disableWorkerRendering: true,
    // For Chinese text whose fonts are not in the file, and for old scans.
    cMapUrl: `${folder}cmaps/`,
    standardFontDataUrl: `${folder}standard_fonts/`,
    wasmUrl: `${folder}wasm/`,
    // The rules of this page allow no code that is made while it runs.
    useWasm: false,
    enableXfa: false,
  });
  return loading.promise.catch((error: { name?: string; message?: string }) => {
    throw new ApiError(error.name === 'PasswordException' ? 'preview_locked' : 'preview_failed', error.message);
  });
}

async function draw(pdf: PDFDocumentProxy, number: number, scale: number): Promise<HTMLCanvasElement> {
  const page = await pdf.getPage(number);
  const viewport = page.getViewport({ scale });
  const canvas = document.createElement('canvas');
  canvas.width = Math.ceil(viewport.width);
  canvas.height = Math.ceil(viewport.height);
  // Drawn by the processor: then the same page always has the same pixels.
  const canvasContext = canvas.getContext('2d', { willReadFrequently: true })!;
  await page.render({ canvas, canvasContext, viewport }).promise;
  page.cleanup();
  return canvas;
}

/** A page as a picture, sharp enough to read. */
export async function drawPdfPage(pdf: PDFDocumentProxy, number: number) {
  const scale = 1.25;
  const sharpness = 2;
  const canvas = await draw(pdf, number, scale * sharpness);
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve));
  if (!blob) throw new ApiError('preview_failed');
  return { blob, width: Math.round(canvas.width / sharpness), height: Math.round(canvas.height / sharpness) };
}

/** What each page looks like in small, as a short text to compare. */
export async function fingerprints(pdf: PDFDocumentProxy, stopped: () => boolean): Promise<string[]> {
  const prints: string[] = [];
  for (let number = 1; number <= pdf.numPages && !stopped(); number++) {
    const canvas = await draw(pdf, number, 0.5);
    const { data } = canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height);
    const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', data));
    prints.push(`${canvas.width}x${canvas.height}:${hash.join('.')}`);
  }
  return prints;
}

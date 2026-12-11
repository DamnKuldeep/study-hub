// pdf.js setup in one place. Fonts and decoders are served from /pdfjs so nothing is fetched from the internet.
import * as pdfjs from 'pdfjs-dist'
import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url'

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl

export type PdfDoc = pdfjs.PDFDocumentProxy
export { TextLayer } from 'pdfjs-dist'

export async function openPdf(url: string): Promise<PdfDoc> {
  const res = await fetch(url)
  if (!res.ok) throw new Error('The PDF file could not be found in your hub.')
  const data = new Uint8Array(await res.arrayBuffer())
  return pdfjs.getDocument({
    data,
    standardFontDataUrl: '/pdfjs/standard_fonts/',
    wasmUrl: '/pdfjs/wasm/',
    iccUrl: '/pdfjs/iccs/',
  }).promise
}

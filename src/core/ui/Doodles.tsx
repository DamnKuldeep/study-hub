import type { ReactNode } from 'react'

/**
 * Small hand-drawn line illustrations, used sparingly as decoration (empty pages, the greeting, the sidebar). They are
 * drawn in the current text colour with the accent on one detail, and are hidden from screen readers.
 */
export type DoodleName = 'book' | 'pencil' | 'atom' | 'graph' | 'bulb' | 'folder' | 'bin' | 'tag' | 'upload' | 'spark'

const ART: Record<DoodleName, ReactNode> = {
  book: (
    <>
      <path d="M12 38c16-6 34-5 48 5 14-10 32-11 48-5v52c-16-6-34-5-48 5-14-10-32-11-48-5z" />
      <path d="M60 43v52" />
      <path className="a" d="M24 55c7-3 14-3 23 0M24 67c7-3 14-3 23 0M24 79c6-2 12-2 19 0" />
      <path d="M73 55c7-3 14-3 23 0M73 67c7-3 12-3 18 0" />
      <path className="a" d="M92 20l2.5 6 6 2.5-6 2.5-2.5 6-2.5-6-6-2.5 6-2.5z" />
    </>
  ),
  pencil: (
    <>
      <path d="M28 92 82 38l14 14-54 54z" />
      <path d="M28 92l-5 17 17-5" />
      <path className="a" d="M74 46l14 14" />
      <path d="M82 38l8-8a6 6 0 0 1 9 0l5 5a6 6 0 0 1 0 9l-8 8" />
      <path d="M26 108c14 2 30 0 44-2" strokeDasharray="2 6" />
    </>
  ),
  atom: (
    <>
      <ellipse cx="60" cy="60" rx="46" ry="17" />
      <ellipse cx="60" cy="60" rx="46" ry="17" transform="rotate(60 60 60)" />
      <ellipse cx="60" cy="60" rx="46" ry="17" transform="rotate(120 60 60)" />
      <circle className="a" cx="60" cy="60" r="6" fill="currentColor" />
      <circle cx="102" cy="48" r="3" fill="currentColor" />
    </>
  ),
  graph: (
    <>
      <path d="M20 16v88h86" />
      <path className="a" d="M26 88c18 0 22-38 38-34 14 3 16 20 24 8 6-9 8-26 14-38" />
      <circle cx="64" cy="54" r="3.5" fill="currentColor" />
      <circle cx="102" cy="24" r="3.5" fill="currentColor" />
      <path d="M34 100v5M52 100v5M70 100v5M88 100v5" />
    </>
  ),
  bulb: (
    <>
      <path d="M60 14a28 28 0 0 0-16 51c5 4 7 9 7 15h18c0-6 2-11 7-15A28 28 0 0 0 60 14z" />
      <path d="M52 90h16M54 99h12" />
      <path className="a" d="M60 30c-9 1-15 8-15 17" />
      <path d="M14 36l9 5M106 36l-9 5M60 2v6M20 70l8-3M100 70l-8-3" />
    </>
  ),
  folder: (
    <>
      <path d="M12 34a8 8 0 0 1 8-8h26l10 12h44a8 8 0 0 1 8 8v44a8 8 0 0 1-8 8H20a8 8 0 0 1-8-8z" />
      <path className="a" d="M12 52h96" />
      <path d="M30 70h30M30 80h20" />
      <path className="a" d="M94 14l2 5 5 2-5 2-2 5-2-5-5-2 5-2z" />
    </>
  ),
  bin: (
    <>
      <path d="M24 38h72" />
      <path d="M32 38l5 62a6 6 0 0 0 6 5h34a6 6 0 0 0 6-5l5-62" />
      <path d="M46 38V26a4 4 0 0 1 4-4h20a4 4 0 0 1 4 4v12" />
      <path className="a" d="M50 54v36M60 54v36M70 54v36" />
    </>
  ),
  tag: (
    <>
      <path d="M14 62V20a6 6 0 0 1 6-6h42l46 46a6 6 0 0 1 0 8L70 108a6 6 0 0 1-8 0z" />
      <circle className="a" cx="38" cy="38" r="7" />
      <path d="M62 62l20 20M54 74l14 14" />
    </>
  ),
  upload: (
    <>
      <path d="M60 78V22" />
      <path className="a" d="m38 44 22-22 22 22" />
      <path d="M18 76v22a6 6 0 0 0 6 6h72a6 6 0 0 0 6-6V76" />
      <path d="M100 36l2 5 5 2-5 2-2 5-2-5-5-2 5-2z" />
    </>
  ),
  spark: (
    <>
      <path className="a" d="M60 14l7 22 22 7-22 7-7 22-7-22-22-7 22-7z" />
      <path d="M96 70l3.5 10 10 3.5-10 3.5L96 97l-3.5-10-10-3.5 10-3.5z" />
    </>
  ),
}

export function Doodle({ name, size = 96 }: { name: DoodleName; size?: number }) {
  return (
    <svg className="doodle" width={size} height={size} viewBox="0 0 120 120" fill="none" stroke="currentColor" strokeWidth={2.6} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {ART[name]}
    </svg>
  )
}

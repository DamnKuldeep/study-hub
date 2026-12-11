/** The Study Hub mark: an open book with a spark of an idea, on a pine-green tile. */
export function Logo({ size = 28 }: { size?: number }) {
  return (
    <svg className="logo" width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <defs>
        <linearGradient id="logo-g" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#3a8a74" />
          <stop offset="1" stopColor="#1d5143" />
        </linearGradient>
      </defs>
      <rect x="2" y="2" width="60" height="60" rx="16" fill="url(#logo-g)" />
      <path d="M13 27c7-3 14-2 19 2 5-4 12-5 19-2v21c-7-3-14-2-19 2-5-4-12-5-19-2z" fill="#fff" fillOpacity="0.16" stroke="#fff" strokeWidth="3" strokeLinejoin="round" />
      <path d="M32 29v21" stroke="#fff" strokeWidth="3" strokeLinecap="round" />
      <path d="M19 35c3-1 6-1 8 0M19 41c3-1 6-1 8 0M37 35c3-1 6-1 8 0M37 41c3-1 5-1 7 0" stroke="#fff" strokeOpacity="0.85" strokeWidth="2.2" strokeLinecap="round" fill="none" />
      <path d="M46 8l2.2 5.8L54 16l-5.8 2.2L46 24l-2.2-5.8L38 16l5.8-2.2z" fill="#ffd36b" />
    </svg>
  )
}

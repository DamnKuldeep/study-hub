interface Props<T extends string> {
  value: T
  options: { id: T; label: string }[]
  onChange: (id: T) => void
}

export function Tabs<T extends string>({ value, options, onChange }: Props<T>) {
  return (
    <div className="tabs" role="tablist">
      {options.map((o) => (
        <button key={o.id} role="tab" aria-selected={value === o.id} onClick={() => onChange(o.id)}>{o.label}</button>
      ))}
    </div>
  )
}

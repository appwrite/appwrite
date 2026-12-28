import { SANDBOXES_PRODUCT_ICON } from '@/lib/sandboxes/product-icon'

const MARKS: Record<string, string> = {
  'node-22': 'JS',
  'python-3.12': 'PY',
  'ubuntu-24.04': 'UB',
}

/** A short neutral mark for an image, so rows read at a glance. */
export function ImageAvatar({
  image,
  className = 'h-8 w-8',
}: {
  image: string
  className?: string
}) {
  return (
    <span
      aria-hidden="true"
      className={`flex shrink-0 items-center justify-center rounded-md bg-muted text-[11px] font-semibold text-muted-foreground ${className}`}
    >
      {MARKS[image] ?? <SANDBOXES_PRODUCT_ICON className="h-4 w-4" />}
    </span>
  )
}

import type { SVGProps } from 'react'

/** YouTube brand mark, filled with `currentColor`. */
export function YouTubeBrandIcon({
  className,
  ...props
}: SVGProps<SVGSVGElement>) {
  return (
    <svg
      viewBox="0 0 24 24"
      aria-hidden
      className={className}
      fill="currentColor"
      {...props}
    >
      <path d="M21.8 8.04s-.2-1.38-.8-1.99c-.76-.8-1.61-.8-2-.85C16.2 5 12 5 12 5s-4.2 0-7 .2c-.39.05-1.24.05-2 .85-.6.61-.8 1.99-.8 1.99S2 9.66 2 11.27v1.52c0 1.62.2 3.24.2 3.24s.2 1.38.79 1.98c.76.8 1.76.77 2.21.86 1.6.15 6.8.2 6.8.2s4.2-.01 7-.21c.39-.05 1.24-.05 2-.85.6-.6.8-1.98.8-1.98s.2-1.62.2-3.24v-1.52c0-1.61-.2-3.23-.2-3.23ZM9.93 14.63V9.01l5.41 2.82-5.41 2.8Z" />
    </svg>
  )
}

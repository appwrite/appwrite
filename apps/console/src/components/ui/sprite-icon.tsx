import type { LucideIcon } from 'lucide-react'
import type { ComponentType, SVGProps } from 'react'
import { getSpriteId, SPRITE_URL, spriteIcons } from '@/lib/icons/sprite'
import { cn } from '@/lib/utils'

/** Lucide icons, or a custom SVG icon component drawn inline (it is not in the sprite). */
type SpriteIconComponent = LucideIcon | ComponentType<SVGProps<SVGSVGElement>>

type SpriteIconProps = {
  icon: SpriteIconComponent
  className?: string
  strokeWidth?: number
}

/** A Lucide icon drawn from the shared sprite; falls back to inline markup for icons outside it. */
export function SpriteIcon({
  icon: Icon,
  className,
  strokeWidth,
}: SpriteIconProps) {
  const id = getSpriteId(Icon)
  if (!spriteIcons.has(id)) {
    return <Icon className={className} strokeWidth={strokeWidth} aria-hidden />
  }
  return (
    <svg
      className={cn('sprite-icon lucide', `lucide-${id}`, className)}
      style={strokeWidth ? { strokeWidth } : undefined}
      aria-hidden
    >
      <use href={`${SPRITE_URL}#${id}`} />
    </svg>
  )
}

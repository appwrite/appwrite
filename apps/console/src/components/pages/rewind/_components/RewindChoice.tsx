import type { ReactNode } from 'react'
import { cn } from '@/lib/utils'

interface RewindChoiceProps {
  isSelected: boolean
  onSelect: () => void
  className?: string
  children: ReactNode
}

/** A pickable card: pink edge and tint when it is the one. */
export function RewindChoice({
  isSelected,
  onSelect,
  className,
  children,
}: RewindChoiceProps) {
  return (
    <button
      type="button"
      aria-pressed={isSelected}
      onClick={onSelect}
      className={cn(
        'cursor-pointer rounded-[10px] border text-start transition-colors duration-200 outline-none focus-visible:ring-2 focus-visible:ring-ring',
        isSelected
          ? 'border-[#fd366e] bg-[#2f1a22]'
          : 'border-[#2d2d31] bg-[#1d1d21] hover:border-[#56565f]',
        className,
      )}
    >
      {children}
    </button>
  )
}

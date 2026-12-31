import { STAMP_ART } from '@/lib/rewind/card-art'
import type { RewindStampId } from '@/lib/rewind/types'

export function RewindStampBadge({
  id,
  isPicked,
  className,
}: {
  id: RewindStampId
  isPicked: boolean
  className?: string
}) {
  const { shape, icon } = STAMP_ART[id]
  return (
    <svg viewBox="0 0 72 72" className={className} aria-hidden>
      <path
        d={shape.path}
        fill={isPicked ? '#fd366e' : '#19191c'}
        className="transition-[fill] duration-200"
      />
      <path
        d={shape.path}
        transform="translate(36 36) scale(.87) translate(-36 -36)"
        fill="none"
        stroke="#fff"
        strokeOpacity=".45"
        strokeWidth="1.2"
      />
      <path
        d={icon}
        transform="translate(22 22) scale(1.17)"
        fill="none"
        stroke="#fff"
        strokeWidth="1.9"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  )
}

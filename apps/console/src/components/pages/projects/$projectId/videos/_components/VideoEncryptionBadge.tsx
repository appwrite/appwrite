import { Lock } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

/** The scheme a protected rendition is encrypted with; nothing for a clear one. */
export function VideoEncryptionBadge({
  encryption,
  className,
}: {
  encryption: string | null | undefined
  className?: string
}) {
  const t = useT()
  if (!encryption) return null
  return (
    <Badge
      variant="info"
      className={cn('shrink-0 gap-1 text-[10px] uppercase', className)}
      title={t('Encrypted with DRM')}
    >
      <Lock className="h-3 w-3" aria-hidden />
      {encryption}
    </Badge>
  )
}

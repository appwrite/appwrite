import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import type { ApiExplorerProjectPlatform } from '@/lib/api-explorer/types'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'

type ApiExplorerPlatformToggleProps = {
  value: ApiExplorerProjectPlatform
  onChange: (platform: ApiExplorerProjectPlatform) => void
  className?: string
}

export function ApiExplorerPlatformToggle({
  value,
  onChange,
  className,
}: ApiExplorerPlatformToggleProps) {
  const t = useT()
  return (
    <ToggleGroup
      type="single"
      variant="outline"
      size="sm"
      value={value}
      onValueChange={(next: string) => {
        if (next !== 'server' && next !== 'client') return
        onChange(next)
      }}
      className={cn('shrink-0', className)}
      aria-label={t('API platform')}
    >
      <ToggleGroupItem
        value="client"
        className="h-9 px-3 text-[13px] font-medium data-[state=on]:bg-muted data-[state=on]:text-foreground"
      >
        {t('Client API')}
      </ToggleGroupItem>
      <ToggleGroupItem
        value="server"
        className="h-9 px-3 text-[13px] font-medium data-[state=on]:bg-muted data-[state=on]:text-foreground"
      >
        {t('Server API')}
      </ToggleGroupItem>
    </ToggleGroup>
  )
}

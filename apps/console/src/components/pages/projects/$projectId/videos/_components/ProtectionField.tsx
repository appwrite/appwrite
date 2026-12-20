import { VideoProtection } from '@appwrite.io/console'
import { Link } from '@tanstack/react-router'
import { AlertTriangle } from 'lucide-react'
import { Label } from '@/components/ui/label'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { useT } from '@/lib/i18n/translate'
import { cn } from '@/lib/utils'
import type { ProtectedOutputIssue } from '@/lib/videos/drm'

const OPTIONS: Array<{
  value: VideoProtection
  label: string
  description: string
}> = [
  {
    value: VideoProtection.None,
    label: 'None',
    description:
      'Segments are stored in the clear. Read permissions decide who can play the video.',
  },
  {
    value: VideoProtection.Drm,
    label: 'DRM',
    description:
      "Renditions are encrypted. A viewer's device gets a license from your DRM provider once Appwrite checks they may watch.",
  },
]

/** None or DRM, with what DRM needs: CMAF or DASH, and an enabled provider. */
export function ProtectionField({
  projectId,
  value,
  onValueChange,
  issue,
  disabled,
  openProvidersInNewTab,
}: {
  projectId: string
  value: VideoProtection
  onValueChange: (value: VideoProtection) => void
  /** Why the chosen output cannot be protected, when known. */
  issue?: ProtectedOutputIssue | null
  disabled?: boolean
  openProvidersInNewTab?: boolean
}) {
  const t = useT()
  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between gap-3">
        <Label className="text-[13px]">{t('Protection')}</Label>
        <Link
          to="/projects/$projectId/videos/providers"
          params={{ projectId }}
          target={openProvidersInNewTab ? '_blank' : undefined}
          className="shrink-0 text-[12px] text-muted-foreground underline-offset-2 hover:text-foreground hover:underline"
        >
          {t('DRM providers')}
        </Link>
      </div>
      <RadioGroup
        value={value}
        onValueChange={(next) => onValueChange(next as VideoProtection)}
        aria-label={t('Protection')}
        className="gap-0 divide-y divide-border overflow-hidden rounded-lg border border-border"
        disabled={disabled}
      >
        {OPTIONS.map((option) => (
          <Label
            key={option.value}
            htmlFor={`video-protection-${option.value}`}
            className={cn(
              'flex min-w-0 cursor-pointer items-center gap-3 px-3 py-3 font-normal leading-5 transition-colors hover:bg-muted/40 sm:px-4',
              value === option.value && 'bg-muted/40',
              disabled && 'cursor-not-allowed opacity-60 hover:bg-transparent',
            )}
          >
            <RadioGroupItem
              id={`video-protection-${option.value}`}
              value={option.value}
            />
            <span className="w-12 shrink-0 text-[13px] font-medium text-foreground">
              {t(option.label)}
            </span>
            <span className="min-w-0 flex-1 text-[13px] leading-5 text-muted-foreground">
              {t(option.description)}
            </span>
          </Label>
        ))}
      </RadioGroup>
      {value === VideoProtection.Drm && issue === 'unlicensed' ? (
        <p
          role="alert"
          className="flex items-start gap-2 text-[12px] text-amber-600 dark:text-amber-400"
        >
          <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
          <span>
            {t(
              'No enabled DRM provider licenses this output yet. Connect and enable one in DRM providers, or clear every profile to create the video without renditions.',
            )}
          </span>
        </p>
      ) : null}
    </div>
  )
}

import { FrameworkIcon } from '@/components/global/shared/FrameworkIcon'
import { PlatformIcon } from '@/components/global/shared/Icon'
import { PackageManagerIcon } from '@/components/global/shared/PackageManagerIcon'
import {
  CLIENT_PLATFORM_OPTIONS,
  SERVER_SDK_OPTIONS,
  type ConnectSdkSelection,
} from '@/components/pages/projects/$projectId/shared/connect-sdks'
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { useT } from '@/lib/i18n/translate'

/**
 * SDK / platform, framework (or language), variant and package manager
 * selects for one SDK choice. Renders inline items for the parent's flex row.
 */
export function ConnectSdkSelectors({
  selection,
  withFrameworks = true,
}: {
  selection: ConnectSdkSelection
  /** Framework and variant selects; off when only the SDK matters. */
  withFrameworks?: boolean
}) {
  const t = useT()
  return (
    <>
      <div className="min-w-[160px]">
        <label className="text-[12px] font-medium text-muted-foreground uppercase tracking-wider block mb-2">
          {t('SDK / Platform')}
        </label>
        <Select
          value={selection.platformId}
          onValueChange={selection.setPlatformId}
        >
          <SelectTrigger className="w-full h-9 text-[13px]">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectGroup>
              <SelectLabel className="text-[11px] font-semibold text-muted-foreground uppercase tracking-wider">
                {t('Client')}
              </SelectLabel>
              {CLIENT_PLATFORM_OPTIONS.map((opt) => (
                <SelectItem key={opt.id} value={opt.id} className="text-[13px]">
                  <span className="flex items-center gap-1.5">
                    {opt.sdkId ? (
                      <FrameworkIcon framework={opt.id} size="sm" />
                    ) : (
                      <PlatformIcon platform={opt.id} size="sm" />
                    )}
                    {opt.label}
                  </span>
                </SelectItem>
              ))}
            </SelectGroup>
            <SelectGroup>
              <SelectLabel className="text-[11px] font-semibold text-muted-foreground uppercase tracking-wider">
                {t('Server')}
              </SelectLabel>
              {SERVER_SDK_OPTIONS.map((opt) => (
                <SelectItem key={opt.id} value={opt.id} className="text-[13px]">
                  <span className="flex items-center gap-1.5">
                    <FrameworkIcon framework={opt.id} size="sm" />
                    {opt.label}
                  </span>
                </SelectItem>
              ))}
            </SelectGroup>
          </SelectContent>
        </Select>
      </div>
      {withFrameworks && selection.frameworkOptions.length > 0 && (
        <div className="min-w-[120px]">
          <label className="text-[12px] font-medium text-muted-foreground uppercase tracking-wider block mb-2">
            {selection.isLanguagePlatform ? t('Language') : t('Framework')}
          </label>
          <Select
            value={selection.frameworkId}
            onValueChange={selection.setFrameworkId}
            disabled={selection.frameworkOptions.length === 1}
          >
            <SelectTrigger className="w-full h-9 text-[13px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {selection.frameworkOptions.map((fw) => (
                <SelectItem key={fw.id} value={fw.id} className="text-[13px]">
                  <span className="flex items-center gap-1.5">
                    <FrameworkIcon framework={fw.icon ?? fw.id} size="sm" />
                    {fw.label}
                  </span>
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      )}
      {withFrameworks &&
        selection.usingVariants &&
        selection.usingVariants.length > 0 && (
          <div className="min-w-[140px]">
            <label className="text-[12px] font-medium text-muted-foreground uppercase tracking-wider block mb-2">
              {t('Using')}
            </label>
            <Select
              value={selection.usingId}
              onValueChange={selection.setUsingId}
              disabled={selection.usingVariants.length === 1}
            >
              <SelectTrigger className="w-full h-9 text-[13px]">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {selection.usingVariants.map((v) => (
                  <SelectItem key={v.id} value={v.id} className="text-[13px]">
                    {v.label}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
        )}
      {selection.packageManagers && selection.packageManagers.length > 0 && (
        <div className="min-w-[100px]">
          <label className="text-[12px] font-medium text-muted-foreground uppercase tracking-wider block mb-2">
            {t('Package manager')}
          </label>
          <Select
            value={selection.packageManagerId}
            onValueChange={selection.setPackageManagerId}
            disabled={selection.packageManagers.length === 1}
          >
            <SelectTrigger className="w-full h-9 text-[13px]">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {selection.packageManagers.map((pm) => (
                <SelectItem key={pm.id} value={pm.id} className="text-[13px]">
                  <span className="flex items-center gap-1.5">
                    <PackageManagerIcon packageManager={pm.id} size="sm" />
                    {pm.label}
                  </span>
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>
      )}
    </>
  )
}

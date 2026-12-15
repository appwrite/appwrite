import { useEffect, useRef, useState } from 'react'
import type { Models } from '@appwrite.io/console'
import { useParams } from '@tanstack/react-router'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { mapAppToMarketplaceApp } from '@/lib/marketplace/map-app'
import {
  buildMarketplaceAppTags,
  MARKETPLACE_CATEGORY_LABELS,
  MARKETPLACE_CATEGORY_ORDER,
  type MarketplaceAppCategory,
} from '@/lib/marketplace/types'
import { useOrganizationApp } from '@/lib/react-query/hooks'
import {
  trimOrEmpty,
  useOrgAppUpdate,
} from './_components/useOrgAppUpdate'
import { DeleteAppCard } from './_components/DeleteAppCard'
import { InstallsChart } from './_components/InstallsChart'
import { useT } from '@/lib/i18n/translate'

export function View() {
  const { orgId, appId } = useParams({ strict: false })
  const { app } = useOrganizationApp(appId)
  if (!app || !orgId) return null

  return <GeneralSettings orgId={orgId} app={app} />
}

function GeneralSettings({ orgId, app }: { orgId: string; app: Models.App }) {
  const t = useT()
  const mapped = mapAppToMarketplaceApp(app, { organizationId: orgId })
  const { submit, isUpdating } = useOrgAppUpdate(orgId, app)

  const handleEnabledToggle = async (enabled: boolean) => {
    statusSavedRef.current = true
    try {
      await submit(
        { enabled },
        {
          successMessage: enabled ? t('App enabled') : t('App disabled'),
        },
      )
    } catch {
      // toast handled in submit
      statusSavedRef.current = false
    }
  }

  const [name, setName] = useState(app.name)
  const [tagline, setTagline] = useState(app.tagline ?? '')
  const [description, setDescription] = useState(app.description ?? '')
  const [category, setCategory] = useState<MarketplaceAppCategory>(
    mapped.category,
  )

  // Toggling status refetches the app; keep unsaved Details edits across it.
  const statusSavedRef = useRef(false)
  const syncedAppRef = useRef(app)

  useEffect(() => {
    if (syncedAppRef.current === app) return
    syncedAppRef.current = app
    if (statusSavedRef.current) {
      statusSavedRef.current = false
      return
    }
    const nextMapped = mapAppToMarketplaceApp(app, { organizationId: orgId })
    setName(app.name)
    setTagline(app.tagline ?? '')
    setDescription(app.description ?? '')
    setCategory(nextMapped.category)
  }, [app, orgId])

  const detailsDirty =
    trimOrEmpty(name) !== app.name ||
    trimOrEmpty(tagline) !== (app.tagline ?? '') ||
    trimOrEmpty(description) !== (app.description ?? '') ||
    category !== mapped.category

  const handleUpdate = async () => {
    if (!trimOrEmpty(name)) return
    try {
      await submit({
        name: trimOrEmpty(name),
        tagline: trimOrEmpty(tagline),
        description: trimOrEmpty(description),
        tags: buildMarketplaceAppTags(category, app.tags ?? []),
      })
    } catch {
      // toast handled in submit
    }
  }

  return (
    <div className="space-y-6">
      <InstallsChart appId={app.$id} />
      <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Details')}
          </h3>
          <p className="text-[13px] text-muted-foreground mt-2">
            {t(
              'Name and descriptions shown on the marketplace listing and OAuth2 consent screen.',
            )}
          </p>
        </div>
        <div className="border-t border-border" />
        <div className="px-6 py-4 space-y-4">
          <div className="space-y-2">
            <Label htmlFor="app-general-name">{t('Name')}</Label>
            <Input
              id="app-general-name"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </div>
          <div className="space-y-2">
            <Label htmlFor="app-general-tagline">{t('Tagline')}</Label>
            <Input
              id="app-general-tagline"
              value={tagline}
              onChange={(e) => setTagline(e.target.value)}
              placeholder={t('Short summary for listings and consent')}
            />
          </div>
          <div className="space-y-2">
            <Label htmlFor="app-general-description">{t('Description')}</Label>
            <Textarea
              id="app-general-description"
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              rows={4}
              className="resize-none"
            />
          </div>
          <div className="space-y-2">
            <Label htmlFor="app-general-category">{t('Category')}</Label>
            <Select
              value={category}
              onValueChange={(value) =>
                setCategory(value as MarketplaceAppCategory)
              }
            >
              <SelectTrigger id="app-general-category">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {MARKETPLACE_CATEGORY_ORDER.map((key) => (
                  <SelectItem key={key} value={key}>
                    {t(MARKETPLACE_CATEGORY_LABELS[key])}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
        </div>
        <div className="px-6 py-4 border-t border-border bg-muted/30">
          <Button
            size="sm"
            className="h-9 text-[13px]"
            disabled={isUpdating || !trimOrEmpty(name) || !detailsDirty}
            onClick={handleUpdate}
          >
            {t('Update')}
          </Button>
        </div>
      </div>

      <div className="rounded-xl border border-border bg-card/50 overflow-hidden">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('App status')}
          </h3>
          <p className="text-[13px] text-muted-foreground mt-2">
            {t('Control whether this app can be used to authorize users.')}
          </p>
        </div>
        <div className="border-t border-border" />
        <div className="px-6 py-4">
          <div className="flex items-center justify-between gap-4">
            <div>
              <Label htmlFor="app-general-enabled">{t('Enabled')}</Label>
              <p className="text-[12px] text-muted-foreground mt-1">
                {app.enabled
                  ? t('This app is enabled and can authorize users.')
                  : t('This app is disabled and cannot authorize users.')}
              </p>
            </div>
            <Switch
              id="app-general-enabled"
              checked={app.enabled}
              onCheckedChange={handleEnabledToggle}
              disabled={isUpdating}
            />
          </div>
        </div>
      </div>

      <DeleteAppCard orgId={orgId} app={app} />
    </div>
  )
}

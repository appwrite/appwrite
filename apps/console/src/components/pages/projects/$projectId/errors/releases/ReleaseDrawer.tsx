import { useEffect, useState } from 'react'
import type { Models } from '@appwrite.io/console'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { BaseDrawer } from '@/components/global/shared/BaseDrawer'
import { DateTimePicker } from '@/components/global/shared/DateTimePicker'
import { useCreateRelease, useUpdateRelease } from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'

const VERSION_MAX_LENGTH = 128
const NOTES_MAX_LENGTH = 16384

type Form = {
  version: string
  environment: string
  status: string
  commit: string
  url: string
  deploymentId: string
  dateReleased: string | null
  notes: string
}

const formFrom = (release: Models.ErrorRelease | null): Form => ({
  version: release?.version ?? '',
  environment: release?.environment ?? '',
  status: release?.status || 'active',
  commit: release?.commit ?? '',
  url: release?.url ?? '',
  deploymentId: release?.deploymentId ?? '',
  dateReleased: release?.dateReleased ?? null,
  notes: release?.notes ?? '',
})

/** Creates a release, or updates one when `release` is set; its version is fixed once created. */
export function ReleaseDrawer({
  projectId,
  open,
  release,
  onOpenChange,
}: {
  projectId: string
  open: boolean
  release: Models.ErrorRelease | null
  onOpenChange: (open: boolean) => void
}) {
  const t = useT()
  const create = useCreateRelease(projectId)
  const update = useUpdateRelease(projectId)
  const [form, setForm] = useState<Form>(() => formFrom(release))
  const isPending = create.isPending || update.isPending

  useEffect(() => {
    if (open) setForm(formFrom(release))
  }, [open, release])

  const set = <Key extends keyof Form>(key: Key, value: Form[Key]) =>
    setForm((previous) => ({ ...previous, [key]: value }))

  const handleOpenChange = (next: boolean) => {
    if (!isPending) onOpenChange(next)
  }

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault()
    const input = {
      environment: form.environment.trim(),
      status: form.status,
      commit: form.commit.trim(),
      url: form.url.trim(),
      deploymentId: form.deploymentId.trim(),
      dateReleased: form.dateReleased ?? undefined,
      notes: form.notes,
    }
    const callbacks = {
      onSuccess: () => {
        toast.success(release ? t('Release updated') : t('Release created'))
        onOpenChange(false)
      },
      onError: (error: unknown) => toast.error(getErrorMessage(error)),
    }
    if (release) {
      update.mutate({ releaseId: release.$id, input }, callbacks)
    } else {
      create.mutate({ version: form.version.trim(), ...input }, callbacks)
    }
  }

  return (
    <BaseDrawer
      open={open}
      onOpenChange={handleOpenChange}
      title={release ? t('Update release') : t('Create release')}
      maxWidth="sm:max-w-lg"
    >
      <>
        <div className="border-t border-border shrink-0" />

        <form onSubmit={handleSubmit} className="flex flex-1 flex-col min-h-0">
          <div className="flex-1 overflow-y-auto">
            <div className="space-y-5 px-6 py-6">
              <div className="space-y-2">
                <Label htmlFor="release-version">{t('Version')}</Label>
                <Input
                  id="release-version"
                  value={form.version}
                  onChange={(event) => set('version', event.target.value)}
                  maxLength={VERSION_MAX_LENGTH}
                  placeholder="1.4.0"
                  disabled={isPending || !!release}
                  required
                />
                <p className="text-[12px] text-muted-foreground">
                  {t(
                    'The release value your apps send with their events. It cannot change once created.',
                  )}
                </p>
              </div>

              <div className="space-y-2">
                <Label htmlFor="release-environment">{t('Environment')}</Label>
                <Input
                  id="release-environment"
                  value={form.environment}
                  onChange={(event) => set('environment', event.target.value)}
                  maxLength={64}
                  placeholder="production"
                  disabled={isPending}
                />
              </div>

              <div className="space-y-2">
                <Label htmlFor="release-status">{t('Status')}</Label>
                <Select
                  value={form.status}
                  onValueChange={(value) => set('status', value)}
                  disabled={isPending}
                >
                  <SelectTrigger id="release-status">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <SelectItem value="active">{t('Active')}</SelectItem>
                    <SelectItem value="archived">{t('Archived')}</SelectItem>
                  </SelectContent>
                </Select>
              </div>

              <div className="space-y-2">
                <Label htmlFor="release-date">{t('Released')}</Label>
                <DateTimePicker
                  id="release-date"
                  value={form.dateReleased}
                  onChange={(value) => set('dateReleased', value)}
                  timeZoneMode="preferred"
                  // The API keeps a stored date when sent none, so only a new release can leave it empty.
                  clearable={!release}
                  className="w-full"
                />
                <p className="text-[12px] text-muted-foreground">
                  {release
                    ? t('Releases are ordered by this date.')
                    : t(
                        'Releases are ordered by this date. Leave it empty to use now.',
                      )}
                </p>
              </div>

              <div className="space-y-2">
                <Label htmlFor="release-commit">{t('Commit')}</Label>
                <Input
                  id="release-commit"
                  value={form.commit}
                  onChange={(event) => set('commit', event.target.value)}
                  maxLength={64}
                  className="font-mono"
                  disabled={isPending}
                />
              </div>

              <div className="space-y-2">
                <Label htmlFor="release-url">{t('URL')}</Label>
                <Input
                  id="release-url"
                  type="url"
                  value={form.url}
                  onChange={(event) => set('url', event.target.value)}
                  maxLength={2048}
                  placeholder="https://"
                  disabled={isPending}
                />
              </div>

              <div className="space-y-2">
                <Label htmlFor="release-deployment">{t('Deployment ID')}</Label>
                <Input
                  id="release-deployment"
                  value={form.deploymentId}
                  onChange={(event) => set('deploymentId', event.target.value)}
                  maxLength={36}
                  className="font-mono"
                  disabled={isPending}
                />
              </div>

              <div className="space-y-2">
                <Label htmlFor="release-notes">{t('Notes')}</Label>
                <Textarea
                  id="release-notes"
                  value={form.notes}
                  onChange={(event) => set('notes', event.target.value)}
                  maxLength={NOTES_MAX_LENGTH}
                  rows={4}
                  disabled={isPending}
                />
              </div>
            </div>
          </div>

          <div className="flex-shrink-0 flex items-center justify-start gap-2 border-t border-border bg-muted/30 px-6 py-4">
            <Button
              type="submit"
              disabled={isPending || (!release && !form.version.trim())}
            >
              {release ? t('Update') : t('Create')}
            </Button>
            <Button
              type="button"
              variant="outline"
              onClick={() => handleOpenChange(false)}
              disabled={isPending}
            >
              {t('Cancel')}
            </Button>
          </div>
        </form>
      </>
    </BaseDrawer>
  )
}

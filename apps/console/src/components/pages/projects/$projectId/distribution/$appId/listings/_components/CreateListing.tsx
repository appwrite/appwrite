import { useState, type FormEvent } from 'react'
import { useNavigate } from '@tanstack/react-router'
import type { DistributionPlatform } from '@appwrite.io/console'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import {
  draftFields,
  listingLocaleError,
  type ListingText,
} from '@/lib/distribution/listings'
import { useT } from '@/lib/i18n/translate'
import { useCreateDistributionListing } from '@/lib/react-query/hooks'
import { cn } from '@/lib/utils'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { PlatformIcon, platformLabel } from '../../../_components/platform'
import { ListingFields } from './ListingFields'

type CreateListingProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  appId: string
  platforms: DistributionPlatform[]
}

export function CreateListing({
  open,
  onOpenChange,
  projectId,
  appId,
  platforms,
}: CreateListingProps) {
  const t = useT()
  const navigate = useNavigate()
  const createListing = useCreateDistributionListing(projectId)
  const [platform, setPlatform] = useState<DistributionPlatform | null>(null)
  const [locale, setLocale] = useState('')
  const [draft, setDraft] = useState<ListingText>({})

  const selected = platform ?? platforms[0] ?? null
  const trimmedLocale = locale.trim()
  const localeMessage = listingLocaleError(trimmedLocale)
  const valid =
    selected !== null && trimmedLocale.length > 0 && localeMessage === null

  const reset = () => {
    setPlatform(null)
    setLocale('')
    setDraft({})
  }

  const handleOpenChange = (next: boolean) => {
    if (createListing.isPending) return
    if (!next) reset()
    onOpenChange(next)
  }

  const handleSubmit = (event: FormEvent) => {
    event.preventDefault()
    if (!valid || !selected) return
    createListing.mutate(
      {
        appId,
        platform: selected,
        locale: trimmedLocale,
        fields: draftFields(selected, draft),
      },
      {
        onSuccess: (listing) => {
          toast.success(t('Listing created'))
          reset()
          onOpenChange(false)
          void navigate({
            to: '/projects/$projectId/distribution/$appId/listings/$listingId',
            params: { projectId, appId, listingId: listing.$id },
          })
        },
        onError: (error) =>
          toast.error(getErrorMessage(error, t('Failed to create listing'))),
      },
    )
  }

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent className="sm:max-w-lg p-0">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Create listing')}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {t(
              'A listing is the store page text of one platform in one locale. A release copies the listings of its platform at its first production submission.',
            )}
          </DialogDescription>
        </DialogHeader>
        <form onSubmit={handleSubmit}>
          <div className="border-t border-border" />
          <div className="max-h-[60dvh] space-y-4 overflow-y-auto px-6 py-4">
            <div className="grid gap-4 sm:grid-cols-2">
              <div className="space-y-2">
                <Label
                  htmlFor="create-listing-platform"
                  className="text-[13px]"
                >
                  {t('Platform')}
                </Label>
                <Select
                  value={selected ?? undefined}
                  onValueChange={(value) => {
                    const next = platforms.find((option) => option === value)
                    if (!next) return
                    setPlatform(next)
                    setDraft(draftFields(next, draft))
                  }}
                  disabled={platforms.length < 2 || createListing.isPending}
                >
                  <SelectTrigger
                    id="create-listing-platform"
                    className="h-9 w-full text-[13px]"
                  >
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {platforms.map((option) => (
                      <SelectItem
                        key={option}
                        value={option}
                        className="text-[13px]"
                      >
                        <PlatformIcon platform={option} />
                        {platformLabel(option)}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
              <div className="space-y-2">
                <Label htmlFor="create-listing-locale" className="text-[13px]">
                  {t('Locale')}
                </Label>
                <Input
                  id="create-listing-locale"
                  dir="ltr"
                  value={locale}
                  onChange={(event) => setLocale(event.target.value)}
                  placeholder="en-US"
                  spellCheck={false}
                  autoComplete="off"
                  autoFocus
                  disabled={createListing.isPending}
                  aria-invalid={localeMessage !== null}
                  className={cn(
                    'h-9 font-mono text-[13px]',
                    localeMessage && 'border-destructive',
                  )}
                />
              </div>
            </div>
            <p
              className={cn(
                'text-[12px]',
                localeMessage ? 'text-destructive' : 'text-muted-foreground',
              )}
            >
              {t(
                localeMessage ??
                  'Use the store locale code, for example en-US or ja. Each platform holds one listing per locale.',
              )}
            </p>
            {selected ? (
              <ListingFields
                id="create-listing"
                platform={selected}
                draft={draft}
                onChange={setDraft}
                disabled={createListing.isPending}
              />
            ) : null}
          </div>
          <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
            <Button
              type="button"
              variant="outline"
              className="h-9 text-[13px]"
              onClick={() => handleOpenChange(false)}
              disabled={createListing.isPending}
            >
              {t('Cancel')}
            </Button>
            <Button
              type="submit"
              className="h-9 text-[13px]"
              disabled={!valid || createListing.isPending}
            >
              {t('Create')}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}

import { useEffect, useMemo, useState } from 'react'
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
import { Switch } from '@/components/ui/switch'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import {
  useBulkWriteMongoDocuments,
  useMongoDocuments,
  useMongoDocumentsCount,
} from '@/lib/react-query/hooks'
import {
  isBsonWrapper,
  isEJsonObject,
  parseShell,
  parseShellDocument,
  type EJson,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import { MongoCodeEditor, MongoQueryInput } from './MongoCodeEditor'
import { MongoDocumentTree } from './MongoValue'

const DEFAULT_UPDATE = '{\n  $set: {\n    \n  }\n}'
const PREVIEW_LIMIT = 3

function tryParseFilter(text: string): EJsonObject | null {
  try {
    return parseShellDocument(text)
  } catch {
    return null
  }
}

/** An update document of operators, or an aggregation pipeline. */
function parseUpdate(
  text: string,
  t: (text: string) => string,
): EJsonObject | EJson[] {
  const value = parseShell(text)
  if (Array.isArray(value)) {
    if (value.length === 0)
      throw new Error(t('Add at least one pipeline stage.'))
    return value
  }
  if (!isEJsonObject(value) || isBsonWrapper(value)) {
    throw new Error(t('Enter an update document or a pipeline.'))
  }
  const keys = Object.keys(value)
  if (keys.length === 0)
    throw new Error(t('Add an update operator such as $set.'))
  if (keys.some((key) => !key.startsWith('$'))) {
    throw new Error(
      t(
        'An update needs operators such as $set. To replace one document, update it from its row.',
      ),
    )
  }
  return value
}

export function MongoBulkWriteDialog({
  open,
  onOpenChange,
  projectId,
  databaseId,
  collection,
  kind,
  initialFilter,
  fields,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  databaseId: string
  collection: string
  kind: 'update' | 'delete'
  initialFilter: string
  fields?: string[]
}) {
  const t = useT()
  const [filterText, setFilterText] = useState(initialFilter)
  const [updateText, setUpdateText] = useState(DEFAULT_UPDATE)
  const [upsert, setUpsert] = useState(false)
  const [confirmName, setConfirmName] = useState('')
  const bulkWrite = useBulkWriteMongoDocuments(
    projectId,
    databaseId,
    collection,
  )

  useEffect(() => {
    if (!open) return
    setFilterText(initialFilter)
    setUpdateText(DEFAULT_UPDATE)
    setUpsert(false)
    setConfirmName('')
  }, [initialFilter, open])

  const debouncedFilterText = useDebouncedValue(filterText, 400)
  const filter = useMemo(
    () => tryParseFilter(debouncedFilterText),
    [debouncedFilterText],
  )
  // The confirmation and the submit both read the live text, so clearing the
  // filter and submitting before the debounce settles still asks for the name.
  const liveFilter = tryParseFilter(filterText)
  const filterValid = liveFilter !== null
  const matchesAll = liveFilter !== null && Object.keys(liveFilter).length === 0

  const count = useMongoDocumentsCount(
    open ? projectId : null,
    databaseId,
    filter ? collection : null,
    filter ?? {},
  )
  const preview = useMongoDocuments(
    open ? projectId : null,
    databaseId,
    filter ? collection : null,
    {
      filter: filter ?? {},
      limit: PREVIEW_LIMIT,
    },
  )

  let updateError: string | null = null
  if (kind === 'update') {
    try {
      parseUpdate(updateText, t)
    } catch (error) {
      updateError = getErrorMessage(error)
    }
  }

  const matched = count.data?.count ?? null
  const needsName = matchesAll
  const canSubmit =
    filterValid &&
    !bulkWrite.isPending &&
    (!needsName || confirmName === collection) &&
    (kind === 'delete' || updateError === null)

  const handleSubmit = async () => {
    if (!canSubmit) return
    try {
      const parsedFilter = parseShellDocument(filterText)
      if (kind === 'update') {
        const result = await bulkWrite.mutateAsync({
          kind: 'update',
          filter: parsedFilter,
          update: parseUpdate(updateText, t),
          upsert,
        })
        // `n` counts upserted documents too, so matched is what was left.
        const matchedCount = (result.n - result.upserted).toLocaleString(getIntlLocale())
        const modifiedCount = result.nModified.toLocaleString(getIntlLocale())
        toast.success(
          result.upserted
            ? t('Matched {matched}, updated {modified}, inserted {inserted}')
                .replace('{matched}', matchedCount)
                .replace('{modified}', modifiedCount)
                .replace('{inserted}', result.upserted.toLocaleString(getIntlLocale()))
            : t('Matched {matched}, updated {modified}')
                .replace('{matched}', matchedCount)
                .replace('{modified}', modifiedCount),
        )
      } else {
        const result = await bulkWrite.mutateAsync({
          kind: 'delete',
          filter: parsedFilter,
        })
        toast.success(
          result.n === 1
            ? t('1 document deleted')
            : t('{count} documents deleted').replace(
                '{count}',
                result.n.toLocaleString(getIntlLocale()),
              ),
        )
      }
      onOpenChange(false)
    } catch (error) {
      toast.error(
        getErrorMessage(
          error,
          kind === 'update'
            ? t('Failed to update documents')
            : t('Failed to delete documents'),
        ),
      )
    }
  }

  const matchedLabel =
    matched === null
      ? count.isFetching
        ? t('Counting matching documents…')
        : t('The number of matching documents is unknown.')
      : matched === 1
        ? t('1 document matches this filter.')
        : t('{count} documents match this filter.').replace(
            '{count}',
            matched.toLocaleString(getIntlLocale()),
          )

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => !bulkWrite.isPending && onOpenChange(next)}
    >
      <DialogContent className="p-0 sm:max-w-2xl">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>
            {kind === 'update' ? t('Update documents') : t('Delete documents')}
          </DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {kind === 'update'
              ? t('Apply an update to every document that matches the filter.')
              : t(
                  'Delete every document that matches the filter. This action cannot be undone.',
                )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="max-h-[min(65dvh,640px)] space-y-4 overflow-y-auto px-6 pt-4 pb-4">
          <div className="space-y-2">
            <Label className="text-[12px] font-medium">{t('Filter')}</Label>
            <MongoQueryInput
              value={filterText}
              onChange={setFilterText}
              onSubmit={() => undefined}
              validate={(text) => {
                parseShellDocument(text)
              }}
              fields={fields}
              placeholder="{ field: 'value' }"
              ariaLabel={t('Filter')}
            />
            <p className="text-[12px] text-muted-foreground">{matchedLabel}</p>
          </div>

          {kind === 'update' ? (
            <>
              <div className="space-y-2">
                <Label className="text-[12px] font-medium">{t('Update')}</Label>
                <MongoCodeEditor
                  value={updateText}
                  onChange={setUpdateText}
                  validate={(text) => {
                    parseShell(text)
                  }}
                  fields={fields}
                  height={180}
                  ariaLabel={t('Update')}
                />
                <p
                  className={
                    updateError
                      ? 'text-[12px] text-destructive'
                      : 'text-[12px] text-muted-foreground'
                  }
                >
                  {updateError ??
                    t(
                      'Use update operators such as $set, $inc and $unset, or an aggregation pipeline.',
                    )}
                </p>
              </div>
              <div className="flex items-center justify-between gap-4 rounded-lg border border-border px-4 py-3">
                <div>
                  <p className="text-[13px] font-medium">{t('Upsert')}</p>
                  <p className="text-[12px] text-muted-foreground">
                    {t('Insert a document when nothing matches the filter.')}
                  </p>
                </div>
                <Switch
                  checked={upsert}
                  onCheckedChange={setUpsert}
                  disabled={bulkWrite.isPending}
                />
              </div>
            </>
          ) : null}

          <div className="space-y-2">
            <p className="text-[12px] font-medium">
              {kind === 'update'
                ? t('Documents to update')
                : t('Documents to delete')}
              <span className="ms-1 font-normal text-muted-foreground">
                (
                {t('first {count}').replace(
                  '{count}',
                  PREVIEW_LIMIT.toLocaleString(getIntlLocale()),
                )}
                )
              </span>
            </p>
            {preview.data && preview.data.documents.length > 0 ? (
              <div className="space-y-2">
                {preview.data.documents.map((document, index) => (
                  <div
                    key={index}
                    className="max-h-40 overflow-auto rounded-lg border border-border bg-card/50 px-3 py-2"
                  >
                    <MongoDocumentTree document={document} />
                  </div>
                ))}
              </div>
            ) : (
              <p className="rounded-lg border border-dashed border-border px-3 py-4 text-center text-[12px] text-muted-foreground">
                {preview.isFetching
                  ? t('Loading documents…')
                  : t('No documents match this filter.')}
              </p>
            )}
          </div>

          {needsName ? (
            <div className="space-y-2">
              <Label
                htmlFor="mongo-bulk-confirm"
                className="text-[12px] font-medium"
              >
                {kind === 'update'
                  ? t(
                      'The filter is empty, so every document is updated. Type the collection name to confirm.',
                    )
                  : t(
                      'The filter is empty, so every document is deleted. Type the collection name to confirm.',
                    )}
              </Label>
              <Input
                id="mongo-bulk-confirm"
                value={confirmName}
                onChange={(event) => setConfirmName(event.target.value)}
                placeholder={collection}
                autoComplete="off"
              />
            </div>
          ) : null}
        </div>
        <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
          <Button
            type="button"
            variant="outline"
            onClick={() => onOpenChange(false)}
            disabled={bulkWrite.isPending}
          >
            {t('Cancel')}
          </Button>
          <Button
            type="button"
            variant={kind === 'delete' ? 'destructive' : 'default'}
            onClick={() => void handleSubmit()}
            disabled={!canSubmit}
          >
            {kind === 'update' ? t('Update documents') : t('Delete documents')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

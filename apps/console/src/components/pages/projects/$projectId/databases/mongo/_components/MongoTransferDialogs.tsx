import { useEffect, useMemo, useRef, useState } from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { FileUp } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Label } from '@/components/ui/label'
import { Progress } from '@/components/ui/progress'
import { RadioGroup, RadioGroupItem } from '@/components/ui/radio-group'
import { Switch } from '@/components/ui/switch'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { downloadAsFile } from '@/lib/utils/database-schema-export'
import { invalidateMongoCollection } from '@/lib/react-query/hooks'
import {
  executeMongoCommand,
  runMongoCommand,
} from '@/lib/react-query/hooks/mongo-databases'
import {
  findCommand,
  insertCommand,
  parseWriteResult,
  type MongoFindQuery,
} from '@/lib/mongo/commands'
import type { EJsonObject } from '@/lib/mongo/ejson'
import {
  MONGO_EXPORT_MAX_DOCUMENTS,
  MONGO_TRANSFER_BATCH_SIZE,
  detectImportFormat,
  documentsToCsv,
  documentsToJson,
  parseCsvDocuments,
  parseJsonDocuments,
  type MongoExportFormat,
} from '@/lib/mongo/transfer'
import { withObjectId } from './MongoDocumentEditorDialog'
import { MongoDocumentTree } from './MongoValue'

const EXPORT_FORMATS: {
  value: MongoExportFormat
  label: string
  description: string
}[] = [
  {
    value: 'ejson',
    label: 'Extended JSON',
    description: 'Keeps every BSON type, so the file imports back exactly.',
  },
  {
    value: 'json',
    label: 'JSON',
    description:
      'Relaxed Extended JSON: easier to read, numbers lose their exact type.',
  },
  {
    value: 'csv',
    label: 'CSV',
    description: 'One column per field path. Arrays are written as JSON.',
  },
]

function fileName(collection: string, format: MongoExportFormat) {
  const safe = collection.replace(/[^\w.-]+/g, '_') || 'documents'
  return `${safe}.${format === 'csv' ? 'csv' : 'json'}`
}

export function MongoExportDialog({
  open,
  onOpenChange,
  projectId,
  databaseId,
  collection,
  query,
  pageDocuments,
  total,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  databaseId: string
  collection: string
  /** The query as typed, with its own skip and limit and no paging. */
  query: Omit<MongoFindQuery, 'limit'> & { limit?: number }
  pageDocuments: EJsonObject[]
  total: number | null
}) {
  const t = useT()
  const [scope, setScope] = useState<'page' | 'all'>('page')
  const [format, setFormat] = useState<MongoExportFormat>('ejson')
  const [progress, setProgress] = useState<number | null>(null)
  const cancelled = useRef(false)

  useEffect(() => {
    if (!open) return
    setScope('page')
    setProgress(null)
    cancelled.current = false
  }, [open])

  const allCount = Math.min(
    total ?? MONGO_EXPORT_MAX_DOCUMENTS,
    MONGO_EXPORT_MAX_DOCUMENTS,
  )
  const exporting = progress !== null

  const readAll = async (): Promise<{
    documents: EJsonObject[]
    incomplete: boolean
  } | null> => {
    const documents: EJsonObject[] = []
    const cap = Math.min(
      query.limit ?? MONGO_EXPORT_MAX_DOCUMENTS,
      MONGO_EXPORT_MAX_DOCUMENTS,
    )
    // Batches page with skip, so they need a stable order.
    const sort =
      query.sort && Object.keys(query.sort).length > 0 ? query.sort : { _id: 1 }
    while (documents.length < cap) {
      if (cancelled.current) return null
      const execution = await executeMongoCommand(
        projectId,
        databaseId,
        findCommand(collection, {
          ...query,
          sort,
          skip: (query.skip ?? 0) + documents.length || undefined,
          limit: Math.min(MONGO_TRANSFER_BATCH_SIZE, cap - documents.length),
        }),
      )
      // A batch the server cut short is fine: the next one skips past what
      // arrived. Only an empty batch ends the read, and an empty batch that
      // was cut short means documents remain that could not be read.
      if (execution.rows.length === 0)
        return { documents, incomplete: execution.truncated }
      documents.push(...execution.rows)
      setProgress(documents.length)
    }
    return { documents, incomplete: false }
  }

  const handleExport = async () => {
    cancelled.current = false
    setProgress(0)
    try {
      const read =
        scope === 'page'
          ? { documents: pageDocuments, incomplete: false }
          : await readAll()
      if (!read) return
      const { documents, incomplete } = read
      const content =
        format === 'csv'
          ? documentsToCsv(documents)
          : documentsToJson(documents, format)
      downloadAsFile(
        content,
        fileName(collection, format),
        format === 'csv' ? 'text/csv;charset=utf-8' : 'application/json',
      )
      if (incomplete) {
        toast.warning(
          t(
            '{count} documents exported. The export stopped early because the server cut a result short.',
          ).replace('{count}', documents.length.toLocaleString(getIntlLocale())),
        )
      } else {
        toast.success(
          documents.length === 1
            ? t('1 document exported')
            : t('{count} documents exported').replace(
                '{count}',
                documents.length.toLocaleString(getIntlLocale()),
              ),
        )
      }
      onOpenChange(false)
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to export documents')))
    } finally {
      setProgress(null)
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) cancelled.current = true
        onOpenChange(next)
      }}
    >
      <DialogContent className="p-0 sm:max-w-lg">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Export documents')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t(
              "The query's filter, projection, sort and collation apply to the export.",
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="space-y-5 px-6 pt-4 pb-4">
          <div className="space-y-2">
            <Label className="text-[12px] font-medium">{t('Documents')}</Label>
            <RadioGroup
              value={scope}
              onValueChange={(value) => setScope(value as 'page' | 'all')}
              className="gap-2"
              disabled={exporting}
            >
              <label className="flex cursor-pointer items-start gap-3 rounded-lg border border-border px-3 py-2.5">
                <RadioGroupItem value="page" className="mt-0.5" />
                <span className="text-[13px]">
                  {t('This page')}
                  <span className="ms-1 text-muted-foreground">
                    ({pageDocuments.length.toLocaleString(getIntlLocale())})
                  </span>
                </span>
              </label>
              <label className="flex cursor-pointer items-start gap-3 rounded-lg border border-border px-3 py-2.5">
                <RadioGroupItem value="all" className="mt-0.5" />
                <span className="text-[13px]">
                  {t('Every result of the query')}
                  <span className="ms-1 text-muted-foreground">
                    (
                    {total === null
                      ? t('up to {count}').replace(
                          '{count}',
                          allCount.toLocaleString(getIntlLocale()),
                        )
                      : allCount.toLocaleString(getIntlLocale())}
                    )
                  </span>
                  {total !== null && total > MONGO_EXPORT_MAX_DOCUMENTS ? (
                    <span className="mt-0.5 block text-[12px] text-muted-foreground">
                      {t(
                        'An export reads at most 50,000 documents. Narrow the filter, or use mongoexport for more.',
                      )}
                    </span>
                  ) : null}
                </span>
              </label>
            </RadioGroup>
          </div>
          <div className="space-y-2">
            <Label className="text-[12px] font-medium">{t('Format')}</Label>
            <RadioGroup
              value={format}
              onValueChange={(value) => setFormat(value as MongoExportFormat)}
              className="gap-2"
              disabled={exporting}
            >
              {EXPORT_FORMATS.map((item) => (
                <label
                  key={item.value}
                  className="flex cursor-pointer items-start gap-3 rounded-lg border border-border px-3 py-2.5"
                >
                  <RadioGroupItem value={item.value} className="mt-0.5" />
                  <span>
                    <span className="block text-[13px]">{t(item.label)}</span>
                    <span className="block text-[12px] text-muted-foreground">
                      {t(item.description)}
                    </span>
                  </span>
                </label>
              ))}
            </RadioGroup>
          </div>
          {exporting && scope === 'all' ? (
            <div className="space-y-1.5">
              <Progress
                value={
                  allCount ? Math.min(100, (progress / allCount) * 100) : 0
                }
              />
              <p className="text-[12px] text-muted-foreground tabular-nums">
                {t('Read {count} of {total}')
                  .replace('{count}', progress.toLocaleString(getIntlLocale()))
                  .replace('{total}', allCount.toLocaleString(getIntlLocale()))}
              </p>
            </div>
          ) : null}
        </div>
        <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
          <Button
            type="button"
            variant="outline"
            onClick={() => {
              cancelled.current = true
              onOpenChange(false)
            }}
          >
            {t('Cancel')}
          </Button>
          <Button
            type="button"
            onClick={() => void handleExport()}
            disabled={exporting}
          >
            {t('Export')}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  )
}

type ImportResult = { inserted: number; failed: number; messages: string[] }

export function MongoImportDialog({
  open,
  onOpenChange,
  projectId,
  databaseId,
  collection,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  databaseId: string
  collection: string
}) {
  const t = useT()
  const queryClient = useQueryClient()
  const inputRef = useRef<HTMLInputElement>(null)
  const [file, setFile] = useState<{ name: string; text: string } | null>(null)
  const [inferTypes, setInferTypes] = useState(true)
  const [stopOnError, setStopOnError] = useState(true)
  const [progress, setProgress] = useState<number | null>(null)
  const [result, setResult] = useState<ImportResult | null>(null)
  const cancelled = useRef(false)

  useEffect(() => {
    if (!open) return
    setFile(null)
    setInferTypes(true)
    setStopOnError(true)
    setProgress(null)
    setResult(null)
    cancelled.current = false
  }, [open])

  const format = file ? detectImportFormat(file.name, file.text) : null
  // Parse once per file and setting, not on every progress update.
  const { documents, parseError } = useMemo((): {
    documents: EJsonObject[]
    parseError: string | null
  } => {
    if (!file) return { documents: [], parseError: null }
    try {
      return {
        documents:
          format === 'csv'
            ? parseCsvDocuments(file.text, { inferTypes })
            : parseJsonDocuments(file.text),
        parseError: null,
      }
    } catch (error) {
      return { documents: [], parseError: getErrorMessage(error) }
    }
  }, [file, format, inferTypes])

  const importing = progress !== null

  const handleFile = async (selected: File | undefined) => {
    if (!selected) return
    setResult(null)
    try {
      setFile({ name: selected.name, text: await selected.text() })
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to read the file')))
    }
  }

  const handleImport = async () => {
    if (!documents.length) return
    cancelled.current = false
    setProgress(0)
    const summary: ImportResult = { inserted: 0, failed: 0, messages: [] }
    const prepared = documents.map(withObjectId)
    try {
      for (
        let start = 0;
        start < prepared.length;
        start += MONGO_TRANSFER_BATCH_SIZE
      ) {
        if (cancelled.current) break
        const batch = prepared.slice(start, start + MONGO_TRANSFER_BATCH_SIZE)
        const reply = await runMongoCommand(projectId, databaseId, {
          ...insertCommand(collection, batch),
          ordered: stopOnError,
        })
        const write = parseWriteResult(reply)
        summary.inserted += write.n
        summary.failed += write.writeErrors.length
        for (const error of write.writeErrors) {
          if (summary.messages.length < 5) {
            summary.messages.push(
              `${t('Document {number}').replace('{number}', String(start + error.index + 1))}: ${error.message}`,
            )
          }
        }
        setProgress(start + batch.length)
        if (stopOnError && write.writeErrors.length > 0) break
      }
      setResult(summary)
      if (summary.failed === 0) {
        toast.success(
          summary.inserted === 1
            ? t('1 document imported')
            : t('{count} documents imported').replace(
                '{count}',
                summary.inserted.toLocaleString(getIntlLocale()),
              ),
        )
      }
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to import documents')))
      setResult(summary)
    } finally {
      setProgress(null)
      await invalidateMongoCollection(
        queryClient,
        { projectId, databaseId },
        collection,
      )
    }
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) cancelled.current = true
        onOpenChange(next)
      }}
    >
      <DialogContent className="p-0 sm:max-w-lg">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Import documents')}</DialogTitle>
          <DialogDescription className="mt-2 text-[13px]">
            {t(
              'A JSON array, newline-delimited JSON (as mongoexport writes) or a CSV file with a header row.',
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />
        <div className="max-h-[min(65dvh,620px)] space-y-4 overflow-y-auto px-6 pt-4 pb-4">
          <input
            ref={inputRef}
            type="file"
            accept=".json,.ndjson,.jsonl,.csv,application/json,text/csv"
            className="hidden"
            onChange={(event) => {
              void handleFile(event.target.files?.[0])
              event.target.value = ''
            }}
          />
          <button
            type="button"
            onClick={() => inputRef.current?.click()}
            onDragOver={(event) => event.preventDefault()}
            onDrop={(event) => {
              event.preventDefault()
              void handleFile(event.dataTransfer.files?.[0])
            }}
            disabled={importing}
            className="flex w-full cursor-pointer flex-col items-center justify-center gap-2 rounded-lg border border-dashed border-border px-4 py-6 text-center transition-colors hover:bg-accent/40 disabled:cursor-not-allowed"
          >
            <FileUp className="h-5 w-5 text-muted-foreground" />
            <span className="text-[13px] font-medium">
              {file ? file.name : t('Choose a file or drop it here')}
            </span>
            <span className="text-[12px] text-muted-foreground">
              .json, .ndjson, .csv
            </span>
          </button>

          {parseError ? (
            <p className="rounded-md border border-destructive/30 bg-destructive/5 px-3 py-2 text-[12px] text-destructive">
              {parseError}
            </p>
          ) : file ? (
            <div className="space-y-2">
              <p className="text-[13px]">
                {documents.length === 1
                  ? t('1 document ready to import.')
                  : t('{count} documents ready to import.').replace(
                      '{count}',
                      documents.length.toLocaleString(getIntlLocale()),
                    )}
              </p>
              {documents[0] ? (
                <div className="max-h-44 overflow-auto rounded-lg border border-border bg-card/50 px-3 py-2">
                  <MongoDocumentTree document={documents[0]} />
                </div>
              ) : null}
            </div>
          ) : null}

          {format === 'csv' ? (
            <div className="flex items-center justify-between gap-4 rounded-lg border border-border px-4 py-3">
              <div>
                <p className="text-[13px] font-medium">{t('Detect types')}</p>
                <p className="text-[12px] text-muted-foreground">
                  {t(
                    'Read numbers, booleans, dates, ObjectIds and JSON cells as their types. Off keeps every value a string.',
                  )}
                </p>
              </div>
              <Switch
                checked={inferTypes}
                onCheckedChange={setInferTypes}
                disabled={importing}
              />
            </div>
          ) : null}

          <div className="flex items-center justify-between gap-4 rounded-lg border border-border px-4 py-3">
            <div>
              <p className="text-[13px] font-medium">
                {t('Stop on the first error')}
              </p>
              <p className="text-[12px] text-muted-foreground">
                {t(
                  'Off inserts every document it can and reports the ones that failed.',
                )}
              </p>
            </div>
            <Switch
              checked={stopOnError}
              onCheckedChange={setStopOnError}
              disabled={importing}
            />
          </div>

          {importing ? (
            <div className="space-y-1.5">
              <Progress
                value={
                  documents.length ? (progress / documents.length) * 100 : 0
                }
              />
              <p className="text-[12px] text-muted-foreground tabular-nums">
                {t('Sent {count} of {total}')
                  .replace('{count}', progress.toLocaleString(getIntlLocale()))
                  .replace('{total}', documents.length.toLocaleString(getIntlLocale()))}
              </p>
            </div>
          ) : null}

          {result && result.failed > 0 ? (
            <div className="space-y-1 rounded-md border border-amber-500/30 bg-amber-500/5 px-3 py-2">
              <p className="text-[12px] font-medium">
                {t('{inserted} imported, {failed} failed')
                  .replace('{inserted}', result.inserted.toLocaleString(getIntlLocale()))
                  .replace('{failed}', result.failed.toLocaleString(getIntlLocale()))}
              </p>
              {result.messages.map((message) => (
                <p
                  key={message}
                  className="font-mono text-[11px] break-words text-muted-foreground"
                >
                  {message}
                </p>
              ))}
            </div>
          ) : null}
        </div>
        <div className="flex flex-col-reverse gap-2 border-t border-border bg-muted/30 px-6 py-4 sm:flex-row sm:justify-end">
          <Button
            type="button"
            variant="outline"
            onClick={() => {
              cancelled.current = true
              onOpenChange(false)
            }}
          >
            {result ? t('Done') : t('Cancel')}
          </Button>
          {!result ? (
            <Button
              type="button"
              onClick={() => void handleImport()}
              disabled={importing || !documents.length || Boolean(parseError)}
            >
              {t('Import')}
            </Button>
          ) : null}
        </div>
      </DialogContent>
    </Dialog>
  )
}

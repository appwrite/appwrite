import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react'
import { useQueryClient } from '@tanstack/react-query'
import { CheckCircle2, Loader2, ScanSearch, XCircle } from 'lucide-react'
import { toast } from 'sonner'
import { RefreshButton } from '@/components/global/shared/RefreshButton'
import { Button } from '@/components/ui/button'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { getIntlLocale } from '@/lib/i18n/date-format'
import { useT } from '@/lib/i18n/translate'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import {
  mongoSchemaQueryOptions,
  useMongoCollection,
  useMongoDatabase,
  useMongoDocuments,
  useMongoDocumentsCount,
  useUpdateMongoValidation,
} from '@/lib/react-query/hooks'
import { readValidation, type MongoValidation } from '@/lib/mongo/commands'
import {
  formatShell,
  parseShellDocument,
  serializeCommand,
  type EJsonObject,
} from '@/lib/mongo/ejson'
import {
  MONGO_SCHEMA_DEFAULT_SAMPLE_SIZE,
  schemaPaths,
  schemaToJsonSchema,
} from '@/lib/mongo/schema'
import { useDatabaseTableOperationsAccess } from '../_components/DatabaseOperationsLockContext'
import { useMongoCollectionHeaderSlot } from './_components/MongoCollectionHeaderSlotContext'
import { MongoCodeEditor } from './_components/MongoCodeEditor'
import { MongoDocumentTree } from './_components/MongoValue'

// MongoDB rejects an empty `required` array, so the starting rules leave it out.
const EMPTY_RULES = `{
  $jsonSchema: {
    bsonType: 'object',
    properties: {}
  }
}`

const LEVELS: {
  value: MongoValidation['level']
  label: string
  description: string
}[] = [
  {
    value: 'strict',
    label: 'Strict',
    description: 'Check every insert and update.',
  },
  {
    value: 'moderate',
    label: 'Moderate',
    description:
      'Check inserts, and updates to documents that already pass. Existing invalid documents can still be updated.',
  },
  {
    value: 'off',
    label: 'Off',
    description: 'Keep the rules but check nothing.',
  },
]

const ACTIONS: {
  value: MongoValidation['action']
  label: string
  description: string
}[] = [
  {
    value: 'error',
    label: 'Error',
    description: 'Reject writes that break the rules.',
  },
  {
    value: 'warn',
    label: 'Warn',
    description: 'Allow the write and record a warning in the server log.',
  },
  {
    value: 'errorAndLog',
    label: 'Error and log',
    description: 'Reject the write and also record it in the server log.',
  },
]

/** `errorAndLog` arrived in MongoDB 8.1; older servers reject it. */
function supportsErrorAndLog(version: string | null | undefined): boolean {
  if (!version) return false
  const [major, minor] = version.split('.').map((part) => Number(part))
  if (!Number.isFinite(major) || !Number.isFinite(minor)) return false
  return major > 8 || (major === 8 && minor >= 1)
}

function parseRules(text: string): EJsonObject | null {
  try {
    return parseShellDocument(text)
  } catch {
    return null
  }
}

function SampleDocument({
  title,
  icon,
  document,
  empty,
  loading,
}: {
  title: string
  icon: ReactNode
  document: EJsonObject | undefined
  empty: string
  loading: boolean
}) {
  const t = useT()
  return (
    <div className="flex min-h-0 flex-col rounded-lg border border-border bg-card/50">
      <div className="flex items-center gap-2 border-b border-border px-4 py-2.5 text-[13px] font-medium">
        {icon}
        {title}
      </div>
      <div className="max-h-64 min-h-24 overflow-auto px-4 py-3">
        {document ? (
          <MongoDocumentTree document={document} />
        ) : (
          <p className="py-4 text-center text-[12px] text-muted-foreground">
            {loading ? t('Loading documents…') : empty}
          </p>
        )}
      </div>
    </div>
  )
}

export function MongoValidationView({
  projectId,
  databaseId,
  collection,
  generate,
  onGenerated,
}: {
  projectId: string
  databaseId: string
  collection: string
  /** Fill the editor with rules generated from a sample when the page opens. */
  generate?: boolean
  onGenerated?: () => void
}) {
  const t = useT()
  const queryClient = useQueryClient()
  const { collection: info, isLoading } = useMongoCollection(
    projectId,
    databaseId,
    collection,
  )
  const saved = useMemo(
    () => readValidation(info?.options ?? {}),
    [info?.options],
  )
  const savedText = saved.validator ? formatShell(saved.validator) : ''
  const { canWrite, writeTooltip } = useDatabaseTableOperationsAccess({
    permissionDeniedTooltip: t(
      "You don't have permission to change validation rules.",
    ),
  })
  const updateValidation = useUpdateMongoValidation(projectId, databaseId)
  const { database } = useMongoDatabase(projectId, databaseId)
  // Offer errorAndLog only where the server accepts it (by the version the
  // database reports), or where it is already saved.
  const actions = ACTIONS.filter(
    (item) =>
      item.value !== 'errorAndLog' ||
      saved.action === 'errorAndLog' ||
      supportsErrorAndLog(database?.version),
  )

  const [text, setText] = useState(savedText || EMPTY_RULES)
  const [level, setLevel] = useState<MongoValidation['level']>(saved.level)
  const [action, setAction] = useState<MongoValidation['action']>(saved.action)
  const [generating, setGenerating] = useState(false)
  const [fields, setFields] = useState<string[]>([])

  // Follow the saved rules when they load or change elsewhere.
  useEffect(() => {
    setText(savedText || EMPTY_RULES)
    setLevel(saved.level)
    setAction(saved.action)
  }, [savedText, saved.level, saved.action])

  const rules = parseRules(text)
  const debouncedText = useDebouncedValue(text, 500)
  const testRules = useMemo(() => parseRules(debouncedText), [debouncedText])
  const hasRules = testRules !== null && Object.keys(testRules).length > 0
  const failingFilter = useMemo(
    (): EJsonObject => (hasRules && testRules ? { $nor: [testRules] } : {}),
    [hasRules, testRules],
  )

  const passing = useMongoDocuments(
    hasRules ? projectId : null,
    databaseId,
    collection,
    {
      filter: testRules ?? {},
      limit: 1,
    },
  )
  const failing = useMongoDocuments(
    hasRules ? projectId : null,
    databaseId,
    collection,
    {
      filter: failingFilter,
      limit: 1,
    },
  )
  const failingCount = useMongoDocumentsCount(
    hasRules ? projectId : null,
    databaseId,
    collection,
    failingFilter,
  )

  const generateRules = useCallback(async () => {
    setGenerating(true)
    try {
      const schema = await queryClient.fetchQuery(
        mongoSchemaQueryOptions(
          projectId,
          databaseId,
          collection,
          MONGO_SCHEMA_DEFAULT_SAMPLE_SIZE,
          {},
          Date.now(),
        ),
      )
      if (schema.sampled === 0) {
        toast.error(t('The collection has no documents to learn rules from.'))
        return
      }
      setText(formatShell(schemaToJsonSchema(schema)))
      setFields(schemaPaths(schema))
      toast.success(
        t('Rules generated from {count} documents').replace(
          '{count}',
          schema.sampled.toLocaleString(getIntlLocale()),
        ),
      )
    } catch (error) {
      toast.error(getErrorMessage(error, t('Failed to sample documents')))
    } finally {
      setGenerating(false)
    }
  }, [collection, databaseId, projectId, queryClient, t])

  const generatedOnce = useRef(false)
  useEffect(() => {
    if (!generate || generatedOnce.current || isLoading) return
    generatedOnce.current = true
    void generateRules().then(() => onGenerated?.())
  }, [generate, generateRules, isLoading, onGenerated])

  // The starter template shown for a collection without rules is not a
  // change until the user edits it.
  const untouched =
    text === (savedText || EMPTY_RULES) &&
    level === saved.level &&
    action === saved.action
  const dirty =
    !untouched &&
    (serializeCommand({ v: rules ?? {} }) !==
      serializeCommand({ v: saved.validator ?? {} }) ||
      level !== saved.level ||
      action !== saved.action)
  const parseError = rules === null

  const handleSave = async () => {
    if (!rules) return
    try {
      await updateValidation.mutateAsync({
        collection,
        validator: rules,
        level,
        action,
      })
      toast.success(
        Object.keys(rules).length === 0
          ? t('Validation rules removed')
          : t('Validation rules updated'),
      )
    } catch (error) {
      toast.error(
        getErrorMessage(error, t('Failed to update validation rules')),
      )
    }
  }

  const reset = () => {
    setText(savedText || EMPTY_RULES)
    setLevel(saved.level)
    setAction(saved.action)
  }

  const { refetch: refetchPassing } = passing
  const { refetch: refetchFailing } = failing
  const { refetch: refetchCount } = failingCount
  const refresh = useCallback(() => {
    void refetchPassing()
    void refetchFailing()
    void refetchCount()
  }, [refetchCount, refetchFailing, refetchPassing])

  // The check card has its own refresh, so the header row stays empty.
  useMongoCollectionHeaderSlot({})

  const failingTotal = failingCount.data?.count ?? null
  const failingSummary = !hasRules
    ? t('Add rules to see which documents pass.')
    : failingTotal === null
      ? failingCount.isFetching
        ? t('Checking existing documents…')
        : ''
      : failingTotal === 0
        ? t('Every existing document passes these rules.')
        : failingTotal === 1 && !failingCount.data?.estimated
          ? t('1 existing document fails these rules.')
          : t('{count} existing documents fail these rules.').replace(
              '{count}',
              `${failingTotal.toLocaleString(getIntlLocale())}${failingCount.data?.estimated ? '+' : ''}`,
            )

  const saveDisabledReason = !canWrite
    ? writeTooltip
    : parseError
      ? t('Fix the rules before saving.')
      : !dirty
        ? t('No changes to save.')
        : undefined

  return (
    <TooltipProvider delayDuration={0}>
      <div className="min-h-0 flex-1 overflow-y-auto px-4 py-4 sm:px-6">
        <div className="mx-auto flex w-full max-w-7xl flex-col gap-4">
          <div className="overflow-hidden rounded-xl border border-border bg-card/50">
            <div className="flex flex-wrap items-start justify-between gap-3 px-6 py-4">
              <div className="min-w-0">
                <h3 className="text-[15px] font-semibold">
                  {t('Validation rules')}
                </h3>
                <p className="mt-2 max-w-2xl text-[13px] text-muted-foreground">
                  {t(
                    'A query filter, usually a $jsonSchema, that every inserted or updated document must match.',
                  )}
                </p>
              </div>
              <Button
                variant="outline"
                size="sm"
                className="h-9 gap-1.5 text-[13px]"
                onClick={() => void generateRules()}
                disabled={generating}
              >
                {generating ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <ScanSearch className="h-3.5 w-3.5" />
                )}
                {t('Generate from documents')}
              </Button>
            </div>
            <div className="border-t border-border" />
            <div className="space-y-4 px-6 py-4">
              <MongoCodeEditor
                value={text}
                onChange={setText}
                validate={(value) => {
                  parseShellDocument(value)
                }}
                fields={fields}
                height={340}
                ariaLabel={t('Validation rules')}
                onSubmit={() => !saveDisabledReason && void handleSave()}
              />
              <div className="grid gap-4 md:grid-cols-2">
                <div className="space-y-2">
                  <Label className="text-[12px] font-medium">
                    {t('Validation level')}
                  </Label>
                  <Select
                    value={level}
                    onValueChange={(value) =>
                      setLevel(value as MongoValidation['level'])
                    }
                  >
                    <SelectTrigger className="h-9 w-full text-[13px]">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {LEVELS.map((item) => (
                        <SelectItem
                          key={item.value}
                          value={item.value}
                          className="text-[13px]"
                        >
                          {t(item.label)}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                  <p className="text-[12px] text-muted-foreground">
                    {t(
                      LEVELS.find((item) => item.value === level)
                        ?.description ?? '',
                    )}
                  </p>
                </div>
                <div className="space-y-2">
                  <Label className="text-[12px] font-medium">
                    {t('Validation action')}
                  </Label>
                  <Select
                    value={action}
                    onValueChange={(value) =>
                      setAction(value as MongoValidation['action'])
                    }
                  >
                    <SelectTrigger className="h-9 w-full text-[13px]">
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {actions.map((item) => (
                        <SelectItem
                          key={item.value}
                          value={item.value}
                          className="text-[13px]"
                        >
                          {t(item.label)}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                  <p className="text-[12px] text-muted-foreground">
                    {t(
                      ACTIONS.find((item) => item.value === action)
                        ?.description ?? '',
                    )}
                  </p>
                </div>
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2 border-t border-border bg-muted/30 px-6 py-4">
              <Tooltip>
                <TooltipTrigger asChild>
                  <span className="inline-flex">
                    <Button
                      size="sm"
                      className="h-9 text-[13px]"
                      disabled={
                        Boolean(saveDisabledReason) ||
                        updateValidation.isPending
                      }
                      onClick={() => void handleSave()}
                    >
                      {t('Update')}
                    </Button>
                  </span>
                </TooltipTrigger>
                {saveDisabledReason ? (
                  <TooltipContent side="top" className="max-w-xs text-xs">
                    {saveDisabledReason}
                  </TooltipContent>
                ) : null}
              </Tooltip>
              <Button
                variant="outline"
                size="sm"
                className="h-9 text-[13px]"
                disabled={!dirty || updateValidation.isPending}
                onClick={reset}
              >
                {t('Reset')}
              </Button>
              <p className="ms-auto text-[12px] text-muted-foreground">
                {t('Save empty rules ({}) to remove validation.')}
              </p>
            </div>
          </div>

          <div className="overflow-hidden rounded-xl border border-border bg-card/50">
            <div className="flex items-start justify-between gap-4 px-6 py-4">
              <div className="min-w-0">
                <h3 className="text-[15px] font-semibold">
                  {t('Check existing documents')}
                </h3>
                <p className="mt-2 text-[13px] text-muted-foreground">
                  {failingSummary}
                </p>
              </div>
              <RefreshButton
                onClick={refresh}
                isRefreshing={
                  passing.isFetching ||
                  failing.isFetching ||
                  failingCount.isFetching
                }
                disabled={!hasRules}
                tooltip={t('Check again')}
              />
            </div>
            <div className="border-t border-border" />
            <div className="grid gap-4 px-6 py-4 lg:grid-cols-2">
              <SampleDocument
                title={t('A document that passes')}
                icon={
                  <CheckCircle2 className="h-4 w-4 text-emerald-600 dark:text-emerald-400" />
                }
                document={passing.data?.documents[0]}
                empty={
                  hasRules
                    ? t('No document passes these rules.')
                    : t('No rules to check.')
                }
                loading={passing.isFetching}
              />
              <SampleDocument
                title={t('A document that fails')}
                icon={<XCircle className="h-4 w-4 text-destructive" />}
                document={failing.data?.documents[0]}
                empty={
                  hasRules
                    ? t('No document fails these rules.')
                    : t('No rules to check.')
                }
                loading={failing.isFetching}
              />
            </div>
          </div>
        </div>
      </div>
    </TooltipProvider>
  )
}

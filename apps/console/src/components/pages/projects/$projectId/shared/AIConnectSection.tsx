import { useId, useMemo, useState } from 'react'
import { ExternalLink, Key, Plus } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { ConnectCodeExample } from '@/components/global/shared/ConnectCodeExample'
import { PostgresCopyableField } from '@/components/pages/projects/$projectId/databases/postgres/_components/PostgresCopyableField'
import { ApiKeyDrawer } from '@/components/pages/projects/$projectId/api-keys/ApiKeyDrawer'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  AI_CONNECT_API_KEY_SCOPES,
  AI_CONNECT_DEFAULT_MODEL,
  getAIConnectEntries,
  getAIOpenAICompatibleBaseUrl,
  type AIConnectCategory,
} from '@/lib/ai/connect-snippets'
import { AI_PARAM_LIMITS } from '@/lib/ai/generations'
import { analyticsAttrs } from '@/lib/analytics-actions'
import { getApiEndpoint } from '@/lib/appwrite/sdk'
import {
  canCreateKey,
  canSeeGatewayProviders,
} from '@/lib/console-access-checks'
import { APPWRITE_PROVIDER_ID, joinModel } from '@/lib/gateway/providers'
import { useT } from '@/lib/i18n/translate'
import {
  useCreateApiKey,
  useGatewayModels,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'

/** Models offered as suggestions. The input takes any model, so this is not a limit. */
const MODEL_SUGGESTIONS_LIMIT = 100

const SELECTOR_LABEL_CLASS =
  'text-[12px] font-medium text-muted-foreground uppercase tracking-wider block mb-2'

const INLINE_CODE_CLASS = 'rounded bg-muted px-1 py-0.5 text-[12px]'

/**
 * A translated sentence that names a piece of code: `{code}` in the text is
 * where the code goes, so each language puts its own words and punctuation
 * around it.
 */
function SentenceWithCode({ text, code }: { text: string; code: string }) {
  const [before, after = ''] = text.split('{code}')
  return (
    <>
      {before}
      <code dir="ltr" className={INLINE_CODE_CLASS}>
        {code}
      </code>
      {after}
    </>
  )
}

export type AIConnectSectionProps = {
  projectId: string
  onViewApiKeys: () => void
}

/**
 * The "AI" tab of the project Connect dialog: how to call the project's models
 * from an SDK, or from a tool that is set up with the OpenAI-compatible base
 * URL and an API key. A sibling of `S3ConnectSection`.
 */
export function AIConnectSection({
  projectId,
  onViewApiKeys,
}: AIConnectSectionProps) {
  const t = useT()
  const entrySelectId = useId()
  const modelInputId = useId()
  const modelSuggestionsId = useId()
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const noCreatePermission = !canCreateKey(access, features)
  const createMutation = useCreateApiKey(projectId)
  const [category, setCategory] = useState<AIConnectCategory>('sdk')
  const [entryIds, setEntryIds] = useState<
    Partial<Record<AIConnectCategory, string>>
  >({})
  // Null until the model is typed: the first Appwrite model is shown until then.
  const [typedModel, setTypedModel] = useState<string | null>(null)
  const [selectedFileIndex, setSelectedFileIndex] = useState(0)
  const [createDrawerOpen, setCreateDrawerOpen] = useState(false)
  const [createdKeySecret, setCreatedKeySecret] = useState<string | null>(null)
  const [copiedField, setCopiedField] = useState<string | null>(null)

  const { models } = useGatewayModels(
    projectId,
    APPWRITE_PROVIDER_ID,
    0,
    MODEL_SUGGESTIONS_LIMIT,
    undefined,
    canSeeGatewayProviders(access, features),
  )
  const modelSuggestions = useMemo(
    () => models.map((model) => joinModel(APPWRITE_PROVIDER_ID, model.$id)),
    [models],
  )
  const defaultModel = modelSuggestions[0] ?? AI_CONNECT_DEFAULT_MODEL
  const modelInput = typedModel ?? defaultModel
  // An emptied input keeps the snippets valid with the default model.
  const model = modelInput.trim() || defaultModel

  const entries = useMemo(() => getAIConnectEntries(category), [category])
  const entry =
    entries.find((item) => item.id === entryIds[category]) ?? entries[0]

  const endpoint = useMemo(
    () => getApiEndpoint(project?.region),
    [project?.region],
  )
  const baseUrl = useMemo(
    () => getAIOpenAICompatibleBaseUrl(endpoint, projectId),
    [endpoint, projectId],
  )

  const codeFiles = useMemo(
    () => entry.files({ endpoint, projectId, baseUrl, model }),
    [entry, endpoint, projectId, baseUrl, model],
  )
  const codeFileTabs = useMemo(
    () =>
      codeFiles.map((file, index) => ({
        id: String(index),
        label: file.label,
      })),
    [codeFiles],
  )
  const fileIndex = selectedFileIndex < codeFiles.length ? selectedFileIndex : 0
  const selectedFile = codeFiles[fileIndex]

  // One array for the life of the section: the drawer starts over when it changes.
  const initialApiKeyScopes = useMemo(() => [...AI_CONNECT_API_KEY_SCOPES], [])

  const handleCategoryChange = (value: string) => {
    setCategory(value as AIConnectCategory)
    setSelectedFileIndex(0)
  }

  const handleEntryChange = (entryId: string) => {
    setEntryIds((current) => ({ ...current, [category]: entryId }))
    setSelectedFileIndex(0)
  }

  const handleCopyKey = (text: string, field: string) => {
    navigator.clipboard.writeText(text)
    setCopiedField(field)
    setTimeout(() => setCopiedField(null), 2000)
  }

  const handleCreateApiKey = (data: {
    name: string
    scopes?: string[]
    expire?: string
  }) => {
    createMutation.mutate(data, {
      onSuccess: (createdKey) => {
        toast.success(t('API key created successfully'))
        if (createdKey?.secret) {
          setCreatedKeySecret(createdKey.secret)
        } else {
          setCreateDrawerOpen(false)
        }
      },
      onError: (error: Error) => {
        toast.error(getErrorMessage(error) || t('Failed to create API key'))
      },
    })
  }

  return (
    <>
      <div className="grid grid-cols-[0.9fr_1.4fr] gap-5 pt-3 min-h-0 flex-1">
        <div className="space-y-3 min-w-0 min-h-0 overflow-y-auto">
          <Tabs
            value={category}
            onValueChange={handleCategoryChange}
            className="w-full"
          >
            <TabsList className="w-full grid grid-cols-2 h-9">
              <TabsTrigger value="sdk" className="text-[13px]">
                {t('SDKs')}
              </TabsTrigger>
              <TabsTrigger value="tool" className="text-[13px]">
                {t('Tools')}
              </TabsTrigger>
            </TabsList>
          </Tabs>

          <div className="grid grid-cols-2 gap-3">
            <div className="min-w-0">
              <label htmlFor={entrySelectId} className={SELECTOR_LABEL_CLASS}>
                {category === 'sdk' ? t('SDK') : t('Tool')}
              </label>
              <Select value={entry.id} onValueChange={handleEntryChange}>
                <SelectTrigger
                  id={entrySelectId}
                  className="w-full h-9 text-[13px] focus-visible:ring-inset"
                >
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {entries.map((item) => (
                    <SelectItem
                      key={item.id}
                      value={item.id}
                      className="text-[13px]"
                    >
                      {item.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="min-w-0">
              <label htmlFor={modelInputId} className={SELECTOR_LABEL_CLASS}>
                {t('Model')}
              </label>
              <Input
                id={modelInputId}
                value={modelInput}
                onChange={(event) => setTypedModel(event.target.value)}
                list={modelSuggestionsId}
                placeholder={defaultModel}
                maxLength={AI_PARAM_LIMITS.model.maxLength}
                spellCheck={false}
                className="h-9 font-mono text-[13px] focus-visible:ring-inset"
              />
              <datalist id={modelSuggestionsId}>
                {modelSuggestions.map((suggestion) => (
                  <option key={suggestion} value={suggestion} />
                ))}
              </datalist>
            </div>
          </div>

          <div className="space-y-2">
            <h4 className="text-[13px] font-semibold text-foreground">
              {entry.openaiCompatible
                ? t('OpenAI-compatible API')
                : t('Server SDK')}
            </h4>
            {entry.openaiCompatible ? (
              <p className="text-[13px] text-muted-foreground leading-relaxed">
                {t(
                  'SDKs and tools that speak the OpenAI API can call every text model of this project: Appwrite models and the models of your own providers. Their requests are saved as generations and count toward usage like any other.',
                )}
              </p>
            ) : (
              <p className="text-[13px] text-muted-foreground leading-relaxed">
                <SentenceWithCode
                  text={t(
                    'Call the AI service from a server SDK or the REST API. Appwrite models work without setup. Models of your own providers are named with the provider ID in front: {code}.',
                  )}
                  code="<providerId>/<model>"
                />
              </p>
            )}
          </div>

          <div className="space-y-3 rounded-xl border border-border bg-muted/30 px-4 py-3">
            {entry.openaiCompatible ? (
              <PostgresCopyableField label={t('Base URL')} value={baseUrl} />
            ) : (
              <>
                <PostgresCopyableField
                  label={t('API endpoint')}
                  value={endpoint}
                />
                <PostgresCopyableField
                  label={t('Project ID')}
                  value={projectId}
                />
              </>
            )}
            <PostgresCopyableField label={t('Model')} value={model} />
            <div className="flex flex-wrap gap-2 border-t border-border pt-3">
              <Button
                variant="secondary"
                size="sm"
                className="h-8 gap-1.5 text-[12px]"
                onClick={() => setCreateDrawerOpen(true)}
                disabled={noCreatePermission}
                title={
                  noCreatePermission
                    ? t("You don't have permission to create API keys.")
                    : undefined
                }
                {...analyticsAttrs('create-api-key')}
              >
                <Plus className="h-3.5 w-3.5" />
                {t('Create AI API key')}
              </Button>
              <Button
                variant="secondary"
                size="sm"
                className="h-8 gap-1.5 text-[12px]"
                onClick={onViewApiKeys}
              >
                <Key className="h-3.5 w-3.5" />
                {t('View API keys')}
              </Button>
            </div>
          </div>

          <p className="text-[13px] text-muted-foreground leading-relaxed">
            <SentenceWithCode
              text={t('The API key needs this scope: {code}.')}
              code="ai.generations.write"
            />{' '}
            {entry.openaiCompatible ? (
              <SentenceWithCode
                text={t(
                  'OpenAI-compatible SDKs and tools send the key as: {code}.',
                )}
                code="Authorization: Bearer"
              />
            ) : (
              <SentenceWithCode
                text={t(
                  'Image, speech and video generations also need: {code}.',
                )}
                code="files.write"
              />
            )}{' '}
            {t('API keys are only shown once at creation.')}
          </p>

          {selectedFile?.path ? (
            <p className="text-[13px] text-muted-foreground leading-relaxed">
              {t('File:')}{' '}
              <code dir="ltr" className={INLINE_CODE_CLASS}>
                {selectedFile.path}
              </code>
            </p>
          ) : null}

          {entry.docsUrl ? (
            <a
              href={entry.docsUrl}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex items-center gap-1.5 link-neutral text-[13px]"
            >
              {t('{name} docs').replace('{name}', entry.name)}
              <ExternalLink className="h-3.5 w-3.5 shrink-0" aria-hidden />
            </a>
          ) : null}
        </div>

        <div className="min-w-0 min-h-0 flex flex-col flex-1">
          {selectedFile ? (
            <ConnectCodeExample
              code={selectedFile.code}
              language={selectedFile.language}
              tabs={codeFileTabs}
              activeTabId={String(fileIndex)}
              onTabChange={(id) => setSelectedFileIndex(Number(id))}
              selectorAriaLabel={t('Select file')}
              fixedHeight="100%"
              className="flex-1 min-h-0"
              wrapLines={selectedFile.language === 'plaintext'}
            />
          ) : null}
        </div>
      </div>

      <ApiKeyDrawer
        open={createDrawerOpen}
        onOpenChange={(open) => {
          setCreateDrawerOpen(open)
          if (!open) setCreatedKeySecret(null)
        }}
        onSubmit={handleCreateApiKey}
        isLoading={createMutation.isPending}
        createdKeySecret={createdKeySecret}
        onCopy={handleCopyKey}
        copiedField={copiedField}
        initialName={t('AI')}
        initialScopes={initialApiKeyScopes}
      />
    </>
  )
}

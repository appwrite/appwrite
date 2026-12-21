import { useEffect, useId, useMemo, useState } from 'react'
import { Check, Copy, ExternalLink, Key, Plus } from 'lucide-react'
import { toast } from 'sonner'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { CodeBlock } from '@/components/global/shared/CodeBlock'
import { ConnectCodeExample } from '@/components/global/shared/ConnectCodeExample'
import { FrameworkIcon } from '@/components/global/shared/FrameworkIcon'
import { PackageManagerIcon } from '@/components/global/shared/PackageManagerIcon'
import { PostgresCopyableField } from '@/components/pages/projects/$projectId/databases/postgres/_components/PostgresCopyableField'
import {
  ApiKeyDrawer,
  type ApiKeyFormData,
} from '@/components/pages/projects/$projectId/api-keys/ApiKeyDrawer'
import { PACKAGE_MANAGER_OPTIONS } from '@/components/pages/projects/$projectId/shared/connect-sdks'
import { getInstallInstructions } from '@/components/pages/projects/$projectId/shared/connect-install'
import { useAnalytics } from '@/hooks/use-analytics'
import { useConsoleProfile } from '@/hooks/use-console-profile'
import {
  AI_CONNECT_API_KEY_SCOPES,
  AI_CONNECT_ENTRIES,
  AI_CONNECT_MODEL_PLACEHOLDER,
  buildAIConnectPrompt,
  getAIConnectDefaultPackageManager,
  getAIConnectEntries,
  getAIConnectModels,
  getAISDKFiles,
  getAIOpenAICompatibleBaseUrl,
} from '@/lib/ai/connect-snippets'
import { AI_PARAM_LIMITS, modelTypeQuery } from '@/lib/ai/generations'
import { analyticsAttrs, ANALYTICS_ACTIONS } from '@/lib/analytics-actions'
import { getApiEndpoint } from '@/lib/appwrite/sdk'
import { canCreateKey, canSeeAIProviders } from '@/lib/console-access-checks'
import { APPWRITE_PROVIDER_ID, joinModel } from '@/lib/ai/providers'
import { useT } from '@/lib/i18n/translate'
import {
  useCreateApiKey,
  useAIModels,
  useOrganizationScopes,
  useProject,
} from '@/lib/react-query/hooks'
import { getErrorMessage } from '@/lib/utils/error-formatting'

/** Models offered as suggestions. The input takes any model, so this is not a limit. */
const MODEL_SUGGESTIONS_LIMIT = 100

/** The samples make text: only text models are suggested. */
const TEXT_MODELS = { filterQueries: [modelTypeQuery('text')] }

const SELECTOR_LABEL_CLASS =
  'text-[12px] font-medium text-muted-foreground uppercase tracking-wider block mb-2'

const GROUP_LABEL_CLASS =
  'text-[11px] font-semibold text-muted-foreground uppercase tracking-wider'

/** The SDKs first, then the tools, as the selector groups them. */
const ENTRY_GROUPS = [
  { label: 'SDKs', entries: getAIConnectEntries('sdk') },
  { label: 'Tools', entries: getAIConnectEntries('tool') },
] as const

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

/** A model the tab opens on, as asked by whoever opened the dialog. */
export type AIConnectPrefill = { model: string }

export type AIConnectSectionProps = {
  projectId: string
  onViewApiKeys: () => void
  /** Opens the tab on the Appwrite SDK with this model. A new object each time it is asked. */
  prefill?: AIConnectPrefill | null
}

/**
 * The "AI" tab of the project Connect dialog: how to call the project's models
 * from an SDK, or from a tool that is set up with the OpenAI-compatible base
 * URL and an API key. Laid out as the SDK tab: the choices on top, the install
 * steps and keys on the left, the code on the right. The Appwrite SDK is
 * picked per language, each with a streaming and a non-streaming sample.
 * A sibling of `S3ConnectSection`.
 */
export function AIConnectSection({
  projectId,
  onViewApiKeys,
  prefill,
}: AIConnectSectionProps) {
  const t = useT()
  const { track } = useAnalytics()
  const entrySelectId = useId()
  const languageSelectId = useId()
  const packageManagerSelectId = useId()
  const modelInputId = useId()
  const modelSuggestionsId = useId()
  const { project } = useProject(projectId)
  const { features } = useConsoleProfile()
  const { access } = useOrganizationScopes(project?.teamId)
  const noCreatePermission = !canCreateKey(access, features)
  const createMutation = useCreateApiKey(projectId)
  const [entryId, setEntryId] = useState(AI_CONNECT_ENTRIES[0].id)
  const [languageId, setLanguageId] = useState('node')
  const [packageManagerId, setPackageManagerId] = useState(() =>
    getAIConnectDefaultPackageManager('node'),
  )
  // Null until the model is typed: the first Appwrite model is shown until then.
  const [typedModel, setTypedModel] = useState<string | null>(
    prefill?.model ?? null,
  )
  const [copiedPrompt, setCopiedPrompt] = useState(false)

  // Opened for a model: the Appwrite SDK, on its streaming sample, calls it.
  useEffect(() => {
    if (!prefill) return
    setEntryId(AI_CONNECT_ENTRIES[0].id)
    setTypedModel(prefill.model)
    setSelectedFileIndex(0)
  }, [prefill])
  const [selectedFileIndex, setSelectedFileIndex] = useState(0)
  const [createDrawerOpen, setCreateDrawerOpen] = useState(false)
  const [createdKeySecret, setCreatedKeySecret] = useState<string | null>(null)
  const [copiedField, setCopiedField] = useState<string | null>(null)

  const { models } = useAIModels(
    projectId,
    APPWRITE_PROVIDER_ID,
    0,
    MODEL_SUGGESTIONS_LIMIT,
    undefined,
    canSeeAIProviders(access, features),
    TEXT_MODELS,
  )
  const entry =
    AI_CONNECT_ENTRIES.find((item) => item.id === entryId) ??
    AI_CONNECT_ENTRIES[0]

  const appwriteModels = useMemo(
    () =>
      models.map((model) => ({
        id: joinModel(APPWRITE_PROVIDER_ID, model.$id),
        supportedParameters: model.supportedParameters,
        contextTokens: model.contextTokens,
      })),
    [models],
  )
  // A tool that sends tools is offered the models that take them.
  const modelSuggestions = useMemo(
    () => getAIConnectModels(appwriteModels, entry).map((model) => model.id),
    [appwriteModels, entry],
  )
  const defaultModel = modelSuggestions[0] ?? AI_CONNECT_MODEL_PLACEHOLDER
  const modelInput = typedModel ?? defaultModel
  // An emptied input keeps the snippets valid with the default model.
  const model = modelInput.trim() || defaultModel
  const contextTokens = appwriteModels.find(
    (item) => item.id === model,
  )?.contextTokens

  const endpoint = useMemo(
    () => getApiEndpoint(project?.region),
    [project?.region],
  )
  const baseUrl = useMemo(
    () => getAIOpenAICompatibleBaseUrl(endpoint, projectId),
    [endpoint, projectId],
  )

  // The Appwrite SDK's samples, one pair per language.
  const sdkSamples = useMemo(
    () => entry.sdks?.({ endpoint, projectId, baseUrl, model }) ?? [],
    [entry, endpoint, projectId, baseUrl, model],
  )
  const sdkSample =
    sdkSamples.find((sample) => sample.id === languageId) ?? sdkSamples[0]
  const packageManagers = sdkSample
    ? PACKAGE_MANAGER_OPTIONS[sdkSample.id]
    : null
  const installInstructions = useMemo(
    () =>
      sdkSample ? getInstallInstructions(sdkSample.id, packageManagerId) : null,
    [sdkSample, packageManagerId],
  )

  const codeFiles = useMemo(
    () =>
      sdkSample
        ? getAISDKFiles(sdkSample)
        : entry.files({ endpoint, projectId, baseUrl, model, contextTokens }),
    [sdkSample, entry, endpoint, projectId, baseUrl, model, contextTokens],
  )
  const codeFileTabs = useMemo(
    () =>
      codeFiles.map((file, index) => ({
        id: String(index),
        // "Streaming" and "Non-streaming" are words; the other labels are file and language names.
        label: sdkSample ? t(file.label) : file.label,
      })),
    [codeFiles, sdkSample, t],
  )
  const fileIndex = selectedFileIndex < codeFiles.length ? selectedFileIndex : 0
  const selectedFile = codeFiles[fileIndex]

  // One array for the life of the section: the drawer starts over when it changes.
  const initialApiKeyScopes = useMemo(() => [...AI_CONNECT_API_KEY_SCOPES], [])

  const handleEntryChange = (nextEntryId: string) => {
    setEntryId(nextEntryId)
    setSelectedFileIndex(0)
  }

  // Each language opens on its streaming sample, with its first package manager.
  const handleLanguageChange = (nextLanguageId: string) => {
    setLanguageId(nextLanguageId)
    setPackageManagerId(getAIConnectDefaultPackageManager(nextLanguageId))
    setSelectedFileIndex(0)
  }

  const prompt = useMemo(
    () =>
      buildAIConnectPrompt({
        projectId,
        projectName: project?.name,
        endpoint,
        entryId: entry.id,
        languageId: sdkSample?.id,
        packageManagerId,
        model,
        contextTokens,
      }),
    [
      projectId,
      project?.name,
      endpoint,
      entry.id,
      sdkSample?.id,
      packageManagerId,
      model,
      contextTokens,
    ],
  )

  const handleCopyPrompt = async () => {
    try {
      await navigator.clipboard.writeText(prompt)
      track(ANALYTICS_ACTIONS['copy-connect-ai-prompt'], { entry: entry.id })
      setCopiedPrompt(true)
      toast.success(t('Prompt copied to clipboard'))
      setTimeout(() => setCopiedPrompt(false), 2000)
    } catch {
      toast.error(t('Failed to copy prompt'))
    }
  }

  const handleCopyKey = (text: string, field: string) => {
    navigator.clipboard.writeText(text)
    setCopiedField(field)
    setTimeout(() => setCopiedField(null), 2000)
  }

  const handleCreateApiKey = (data: ApiKeyFormData) => {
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
      <div className="shrink-0 flex flex-wrap items-end gap-4 pt-4 pb-4 border-b border-border">
        <div className="min-w-[180px]">
          <label htmlFor={entrySelectId} className={SELECTOR_LABEL_CLASS}>
            {t('SDK / Tool')}
          </label>
          <Select value={entry.id} onValueChange={handleEntryChange}>
            <SelectTrigger
              id={entrySelectId}
              className="w-full h-9 text-[13px] focus-visible:ring-inset"
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {ENTRY_GROUPS.map((group) => (
                <SelectGroup key={group.label}>
                  <SelectLabel className={GROUP_LABEL_CLASS}>
                    {t(group.label)}
                  </SelectLabel>
                  {group.entries.map((item) => (
                    <SelectItem
                      key={item.id}
                      value={item.id}
                      className="text-[13px]"
                    >
                      {item.name}
                    </SelectItem>
                  ))}
                </SelectGroup>
              ))}
            </SelectContent>
          </Select>
        </div>
        {sdkSample ? (
          <div className="min-w-[140px]">
            <label htmlFor={languageSelectId} className={SELECTOR_LABEL_CLASS}>
              {t('Language')}
            </label>
            <Select value={sdkSample.id} onValueChange={handleLanguageChange}>
              <SelectTrigger
                id={languageSelectId}
                className="w-full h-9 text-[13px] focus-visible:ring-inset"
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {sdkSamples.map((sample) => (
                  <SelectItem
                    key={sample.id}
                    value={sample.id}
                    className="text-[13px]"
                  >
                    <span className="flex items-center gap-1.5">
                      <FrameworkIcon framework={sample.id} size="sm" />
                      {sample.label}
                    </span>
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
        ) : null}
        {sdkSample && packageManagers && packageManagers.length > 0 ? (
          <div className="min-w-[100px]">
            <label
              htmlFor={packageManagerSelectId}
              className={SELECTOR_LABEL_CLASS}
            >
              {t('Package manager')}
            </label>
            <Select
              value={packageManagerId}
              onValueChange={setPackageManagerId}
              disabled={packageManagers.length === 1}
            >
              <SelectTrigger
                id={packageManagerSelectId}
                className="w-full h-9 text-[13px] focus-visible:ring-inset"
              >
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {packageManagers.map((pm) => (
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
        ) : null}
        <div className="min-w-[200px] flex-1 max-w-[280px]">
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
        <div className="ms-auto flex shrink-0 items-end self-end">
          <Button
            type="button"
            variant="outline"
            size="sm"
            className="h-9 gap-1.5 text-[12px]"
            data-analytics-track="manual"
            onClick={() => void handleCopyPrompt()}
          >
            {copiedPrompt ? (
              <Check className="h-3.5 w-3.5" />
            ) : (
              <Copy className="h-3.5 w-3.5" />
            )}
            {t('Copy prompt')}
          </Button>
        </div>
      </div>

      <div className="grid grid-cols-[0.9fr_1.4fr] gap-6 pt-4 min-h-0 flex-1">
        <div className="space-y-4 min-w-0 min-h-0 overflow-y-auto">
          {installInstructions ? (
            <div className="space-y-4">
              <h4 className="text-[13px] font-semibold text-foreground">
                {t(installInstructions.title)}
              </h4>
              {installInstructions.options.map((option) => (
                <CodeBlock
                  key={option.label}
                  code={option.code}
                  language={option.language ?? 'plaintext'}
                  label={t(option.label)}
                  showCopy={true}
                />
              ))}
            </div>
          ) : null}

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
        projectId={projectId}
        initialName={t('AI')}
        initialScopes={initialApiKeyScopes}
      />
    </>
  )
}

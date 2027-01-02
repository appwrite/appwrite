/**
 * Manual Create View
 *
 * Create a function and upload a .tar or .tar.gz file as the first deployment.
 * No Git connection.
 */

import { useState, useEffect, useRef, useMemo } from 'react'
import { useParams, useNavigate } from '@tanstack/react-router'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Button } from '@/components/ui/button'
import { Switch } from '@/components/ui/switch'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { IdInput } from '@/components/ui/id-input'
import { WizardLayout } from '@/components/global/shared/WizardLayout'
import { RuntimeIcon } from '@/components/global/shared/RuntimeIcon'
import { FileArchive, Upload, X } from 'lucide-react'
import { useQueryClient } from '@tanstack/react-query'
import { toast } from 'sonner'
import { ID, Runtime } from '@appwrite.io/console'
import { sdk } from '@/lib/appwrite/sdk'
import {
  useProject,
  useProjectRuntimes,
  useFunctionSpecifications,
  useFunctionFrameworks,
} from '@/lib/react-query/hooks'
import {
  FrameworkSelect,
  NO_FRAMEWORK,
  nextFrameworkDefault,
} from './_components/FrameworkSelect'
import { UpgradePlanLink } from '@/components/global/shared/UpgradePlanLink'
import {
  getFirstEnabledSpecification,
  isSpecificationAllowedInPlan,
  hasUnavailableSpecifications,
  SpecificationType,
} from '@/lib/specifications'
import { useFunctionWizard } from './WizardContext'
import { FunctionDomainCard } from './_components/FunctionDomainCard'
import { VariablesSettingsCard } from '@/components/global/shared/VariablesSettingsCard'
import type { FunctionWizardVariable } from './RepositoryConfigView'
import { getErrorMessage } from '@/lib/utils/error-formatting'
import { useT } from '@/lib/i18n/translate'
import { validateVariables } from '@/lib/variables'
import { cn } from '@/lib/utils'
import { formatDecimalBytes } from '@/lib/utils/byte-display-unit'
import {
  DEPLOYMENT_ARCHIVE_ACCEPT,
  isDeploymentArchive,
} from '@/lib/deployment-archive'

interface ManualCreateViewProps {
  runtimeFromSearch?: string
}

export function ManualCreateView({ runtimeFromSearch }: ManualCreateViewProps) {
  const t = useT()
  const { projectId } = useParams({ strict: false })
  const { project } = useProject(projectId)
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const fileInputRef = useRef<HTMLInputElement>(null)
  const { generateDomain, updateFormData } = useFunctionWizard()

  const [functionName, setFunctionName] = useState('')
  const [functionId, setFunctionId] = useState<string | undefined>()
  const [runtime, setRuntime] = useState(runtimeFromSearch || '')
  const [framework, setFramework] = useState(NO_FRAMEWORK)
  const [entrypoint, setEntrypoint] = useState('')
  const [commands, setCommands] = useState('')
  const [domain, setDomain] = useState('')
  const [domainValid, setDomainValid] = useState(false)
  // Domain follows the function name until the user edits it
  const domainEditedRef = useRef(false)
  const [variables, setVariables] = useState<FunctionWizardVariable[]>([])
  const [isPublic, setIsPublic] = useState(true)
  const [specification, setSpecification] = useState('')
  const [file, setFile] = useState<File | null>(null)
  const [isDeploying, setIsDeploying] = useState(false)
  const [isDragging, setIsDragging] = useState(false)

  const handleFileSelect = (files: FileList | null) => {
    const selected = files?.[0]
    if (!selected) return
    if (!isDeploymentArchive(selected)) {
      toast.error(t('Only .tar and .tar.gz files are supported'))
      if (fileInputRef.current) fileInputRef.current.value = ''
      return
    }
    setFile(selected)
  }

  const clearFile = () => {
    setFile(null)
    if (fileInputRef.current) fileInputRef.current.value = ''
  }

  const handleDragOver = (e: React.DragEvent) => {
    e.preventDefault()
    e.stopPropagation()
    setIsDragging(true)
  }

  const handleDragLeave = (e: React.DragEvent) => {
    e.preventDefault()
    e.stopPropagation()
    setIsDragging(false)
  }

  const handleDrop = (e: React.DragEvent) => {
    e.preventDefault()
    e.stopPropagation()
    setIsDragging(false)
    handleFileSelect(e.dataTransfer.files)
  }

  const { data: runtimesData } = useProjectRuntimes(projectId)
  const { data: specificationsData } = useFunctionSpecifications(
    projectId,
    SpecificationType.Builds,
  )
  const { frameworks } = useFunctionFrameworks(projectId)
  const selectedFramework = frameworks.find((f) => f.key === framework)
  const allRuntimes = runtimesData?.runtimes ?? []
  const runtimes = selectedFramework
    ? allRuntimes.filter((r) =>
        selectedFramework.runtimes.includes(r.$id || r.key),
      )
    : allRuntimes

  const chooseFramework = (key: string) => {
    setFramework(key)
    const chosen = frameworks.find((f) => f.key === key)
    setEntrypoint(
      nextFrameworkDefault(
        entrypoint,
        selectedFramework?.entrypoint,
        chosen?.entrypoint,
      ),
    )
    setCommands(
      nextFrameworkDefault(
        commands,
        selectedFramework?.installCommand,
        chosen?.installCommand,
      ),
    )
    if (chosen && !chosen.runtimes.includes(runtime)) {
      const allowed = allRuntimes.find((r) =>
        chosen.runtimes.includes(r.$id || r.key),
      )
      setRuntime(allowed ? allowed.$id || allowed.key : '')
    }
  }
  const specifications = useMemo(
    () => specificationsData?.specifications ?? [],
    [specificationsData],
  )

  useEffect(() => {
    if (specifications.length > 0 && !specification) {
      const first = getFirstEnabledSpecification(specifications)
      if (first?.slug) setSpecification(first.slug)
    }
  }, [specifications, specification])

  useEffect(() => {
    if (runtimeFromSearch) setRuntime((current) => current || runtimeFromSearch)
  }, [runtimeFromSearch])

  useEffect(() => {
    if (functionName && !domainEditedRef.current) {
      setDomain(generateDomain(functionName))
    }
  }, [functionName, generateDomain])

  const handleDeploy = async () => {
    if (!projectId) return
    const selectedRuntime = Object.values(Runtime).find((id) => id === runtime)
    if (!functionName || !selectedRuntime) {
      toast.error(t('Please fill in function name and runtime'))
      return
    }
    if (!domain.trim()) {
      toast.error(t('Please enter a domain'))
      return
    }
    if (!file) {
      toast.error(t('Please upload a .tar or .tar.gz file'))
      return
    }

    // Reject an unusable key before the resource is created, so a rejected
    // variable cannot leave a half-configured function behind. Only the rows
    // that get written are checked -- the keyless ones are skipped below.
    const validationError = validateVariables(
      variables.filter((v) => v.key.trim()),
    )
    if (validationError) {
      toast.error(validationError)
      return
    }

    setIsDeploying(true)
    const projectSdk = sdk.forProject(projectId)
    const reservedIds = ['create', 'editor', 'templates']
if (functionId && reservedIds.includes(functionId.trim().toLowerCase())) {
  toast.error(t('Function ID cannot be a reserved route name'))
  setIsDeploying(false)
  return
}

    const finalFunctionId = (functionId?.trim() || ID.unique()) as string
    const domainTrimmed = domain.toLowerCase().trim()

    let created = false
    try {
      await projectSdk.functions.create({
        functionId: finalFunctionId,
        name: functionName.trim(),
        runtime: selectedRuntime,
        execute: isPublic ? ['any'] : [],
        enabled: true,
        entrypoint: entrypoint.trim() || undefined,
        commands: commands.trim() || undefined,
        buildSpecification: specification || undefined,
        framework: selectedFramework?.key,
      })
      created = true

      await projectSdk.proxy.createFunctionRule({
        domain: domainTrimmed,
        functionId: finalFunctionId,
      })

      for (const v of variables) {
        if (!v.key.trim()) continue
        await projectSdk.functions.createVariable({
          functionId: finalFunctionId,
          variableId: ID.unique(),
          key: v.key.trim(),
          value: v.value,
          secret: v.secret,
        })
      }

      const deployment = await projectSdk.functions.createDeployment({
        functionId: finalFunctionId,
        code: file,
        activate: true,
        entrypoint: entrypoint.trim() || undefined,
        commands: commands.trim() || undefined,
      })

      updateFormData({
        createdFunctionId: finalFunctionId,
        createdDeploymentId: deployment.$id,
      })

      await queryClient.refetchQueries({
        queryKey: ['functions', 'project', projectId],
      })

      navigate({
        to: '/projects/$projectId/functions/create/deploying',
        params: { projectId },
        search: { functionId: finalFunctionId, deploymentId: deployment.$id },
      })
    } catch (err: unknown) {
      toast.error(getErrorMessage(err, t('Failed to create function')))
      // The function exists by now. Leaving the owner on this form would make
      // the next attempt create a second one, so open the function instead.
      if (created) {
        await queryClient.refetchQueries({
          queryKey: ['functions', 'project', projectId],
        })
        navigate({
          to: '/projects/$projectId/functions/$functionId',
          params: { projectId, functionId: finalFunctionId },
        })
        return
      }
      setIsDeploying(false)
    }
  }

  return (
    <WizardLayout
      title={t('Create function')}
      showBackButton
      backButtonLabel={t('Back')}
      fallbackPath={`/projects/${projectId}/functions`}
      onClose={() =>
        navigate({
          to: '/projects/$projectId/functions',
          params: { projectId: projectId! },
        })
      }
      onBack={() =>
        navigate({
          to: '/projects/$projectId/functions/create',
          params: { projectId: projectId! },
        })
      }
      fullscreen
      maxWidth="max-w-[1400px]"
      footerAlign="right"
      footer={
        <>
          <Button
            variant="outline"
            onClick={() =>
              navigate({
                to: '/projects/$projectId/functions',
                params: { projectId: projectId! },
              })
            }
            disabled={isDeploying}
          >
            {t('Cancel')}
          </Button>
          <Button
            onClick={handleDeploy}
            disabled={
              isDeploying ||
              !functionName ||
              !runtime ||
              !domain.trim() ||
              !domainValid ||
              !file
            }
          >
            {t('Create and deploy')}
          </Button>
        </>
      }
    >
      <div className="rounded-xl border border-border bg-card/50 overflow-hidden mb-6">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Details')}
          </h3>
        </div>
        <div className="border-t border-border" />
        <div className="px-6 py-4 space-y-4">
          <div className="space-y-2">
            <Label htmlFor="function-name" className="text-[13px]">
              {t('Function name')}
            </Label>
            <Input
              id="function-name"
              value={functionName}
              onChange={(e) => setFunctionName(e.target.value)}
              placeholder={t('My function')}
              className="h-9 text-[13px]"
            />
          </div>
          <div className="space-y-2">
            <Label className="text-[13px]">{t('Function ID')}</Label>
            <IdInput
              value={functionId}
              onChange={setFunctionId}
              placeholder={t('Auto-generated')}
            />
          </div>
          <FrameworkSelect
            frameworks={frameworks}
            value={framework}
            onChange={chooseFramework}
          />
          <div className="space-y-2">
            <Label className="text-[13px]">{t('Runtime')}</Label>
            <Select value={runtime} onValueChange={setRuntime}>
              <SelectTrigger className="h-9 text-[13px]">
                <SelectValue placeholder={t('Select runtime')} />
              </SelectTrigger>
              <SelectContent>
                {runtimes.map((r) => (
                  <SelectItem key={r.$id} value={r.$id || r.key}>
                    <div className="flex items-center gap-2">
                      <RuntimeIcon runtime={r.$id || r.key} size="sm" />
                      <span>
                        {r.name} {r.version}
                      </span>
                    </div>
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
          </div>
          <div className="space-y-2">
            <Label htmlFor="entrypoint" className="text-[13px]">
              {t('Entrypoint')}
            </Label>
            <Input
              id="entrypoint"
              value={entrypoint}
              onChange={(e) => setEntrypoint(e.target.value)}
              placeholder="src/main.js"
              className="h-9 text-[13px] font-mono"
            />
          </div>
          <div className="space-y-2">
            <Label htmlFor="commands" className="text-[13px]">
              {t('Build commands')}
            </Label>
            <Input
              id="commands"
              value={commands}
              onChange={(e) => setCommands(e.target.value)}
              placeholder="npm install"
              className="h-9 text-[13px] font-mono"
            />
          </div>
          <div className="flex items-center justify-between">
            <div>
              <Label className="text-[13px]">{t('Public')}</Label>
              <p className="text-[11px] text-muted-foreground">
                {t('Allow anyone to execute this function (execute role: any)')}
              </p>
            </div>
            <Switch checked={isPublic} onCheckedChange={setIsPublic} />
          </div>
          {specifications.length > 0 && (
            <div className="space-y-2">
              <Label htmlFor="specification" className="text-[13px]">
                {t('Compute')}
              </Label>
              <Select
                value={specification || undefined}
                onValueChange={setSpecification}
              >
                <SelectTrigger id="specification" className="h-9 text-[13px]">
                  <SelectValue placeholder={t('Select specification')} />
                </SelectTrigger>
                <SelectContent>
                  {specifications
                    .filter((s) => s.slug?.trim())
                    .map((spec) => (
                      <SelectItem
                        key={spec.slug}
                        value={spec.slug}
                        disabled={!isSpecificationAllowedInPlan(spec)}
                      >
                        {spec.cpus} CPU, {spec.memory}MB RAM
                      </SelectItem>
                    ))}
                </SelectContent>
              </Select>
              <p className="text-[11px] text-muted-foreground">
                {t('Runtime specification for your function')}
              </p>
              {hasUnavailableSpecifications(specifications) && (
                <p className="text-[11px] text-muted-foreground">
                  <UpgradePlanLink
                    orgId={project?.teamId}
                    analytics="function-create-manual-spec-upgrade"
                  />{' '}
                  {t('to unlock additional specifications.')}
                </p>
              )}
            </div>
          )}
        </div>
      </div>

      <FunctionDomainCard
        domain={domain}
        setDomain={setDomain}
        domainValid={domainValid}
        setDomainValid={setDomainValid}
        onEdit={() => {
          domainEditedRef.current = true
        }}
      />

      <div className="rounded-xl border border-border bg-card/50 overflow-hidden mb-6">
        <div className="px-6 py-4">
          <h3 className="text-[15px] font-semibold text-foreground">
            {t('Upload code')}
          </h3>
          <p className="text-[12px] text-muted-foreground mt-1">
            {t(
              'Upload a .tar or .tar.gz archive containing your function code',
            )}
          </p>
        </div>
        <div className="border-t border-border" />
        <div className="px-6 py-4">
          <input
            ref={fileInputRef}
            type="file"
            accept={DEPLOYMENT_ARCHIVE_ACCEPT}
            className="hidden"
            onChange={(e) => handleFileSelect(e.target.files)}
          />
          {!file ? (
            <button
              type="button"
              onDragOver={handleDragOver}
              onDragLeave={handleDragLeave}
              onDrop={handleDrop}
              onClick={() => fileInputRef.current?.click()}
              className={cn(
                'flex w-full flex-col items-center justify-center rounded-lg border-2 border-dashed py-12 px-6 cursor-pointer transition-colors outline-none focus-visible:border-ring focus-visible:ring-ring/50 focus-visible:ring-[3px]',
                isDragging
                  ? 'border-primary bg-primary/5'
                  : 'border-border hover:border-muted-foreground hover:bg-accent/50',
              )}
            >
              <span className="pointer-events-none flex flex-col items-center">
                <Upload className="h-8 w-8 text-muted-foreground mb-3" />
                <span className="text-[13px] font-medium text-foreground">
                  {t('Drop your file here or click to browse')}
                </span>
              </span>
            </button>
          ) : (
            <div className="flex items-center gap-3 rounded-lg border border-border bg-background px-4 py-3">
              <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-muted">
                <FileArchive className="h-5 w-5 text-muted-foreground" />
              </div>
              <div className="flex-1 min-w-0">
                <p className="truncate text-[13px] font-medium text-foreground">
                  {file.name}
                </p>
                <p className="text-[12px] text-muted-foreground">
                  {formatDecimalBytes(file.size)}
                </p>
              </div>
              <Button
                variant="ghost"
                size="sm"
                onClick={clearFile}
                aria-label={t('Remove file')}
                className="h-8 w-8 p-0"
                disabled={isDeploying}
              >
                <X className="h-4 w-4" />
              </Button>
            </div>
          )}
        </div>
      </div>

      <VariablesSettingsCard
        variant="wizard"
        variables={variables}
        onChange={setVariables}
      />
    </WizardLayout>
  )
}

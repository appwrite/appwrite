import { useEffect, useMemo, useState } from 'react'
import { ChevronDown } from 'lucide-react'
import { SearchableSelect } from '@/components/global/shared/SearchableSelect'
import { SpecificationsUpgradeNote } from '@/components/global/shared/SpecificationsUpgradeNote'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { IdInput } from '@/components/ui/id-input'
import { Label } from '@/components/ui/label'
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from '@/components/ui/collapsible'
import { Textarea } from '@/components/ui/textarea'
import { useT } from '@/lib/i18n/translate'
import { useFunctionSpecifications } from '@/lib/react-query/hooks'
import {
  SpecificationType,
  hasUnavailableSpecifications,
  isSpecificationAllowedInPlan,
} from '@/lib/specifications'

/**
 * Names of the images Cloud runs (`app/config/sandboxes.php`), to label
 * sandboxes; names are product names, not copy. Every new sandbox runs
 * `universal`, so there is no choice to make. The others are retired images
 * older sandboxes keep.
 */
export const SANDBOX_IMAGES: { id: string; name: string }[] = [
  { id: 'universal', name: 'Universal' },
  { id: 'node-22', name: 'Node.js 22' },
  { id: 'python-3.12', name: 'Python 3.12' },
  { id: 'ubuntu-24.04', name: 'Ubuntu 24.04' },
]

/**
 * Sizes Cloud offers, as the API names them: every function specification
 * (`app/config/sandboxes.php`). The plan narrows them as it does for function
 * runtimes, so the picker reads which are enabled from the function
 * specifications list.
 */
export const SANDBOX_SPECIFICATIONS = [
  { id: 's-0.5vcpu-512mb', label: '0.5 vCPU, 512 MB' },
  { id: 's-1vcpu-512mb', label: '1 vCPU, 512 MB' },
  { id: 's-1vcpu-1gb', label: '1 vCPU, 1 GB' },
  { id: 's-2vcpu-2gb', label: '2 vCPU, 2 GB' },
  { id: 's-2vcpu-4gb', label: '2 vCPU, 4 GB' },
  { id: 's-4vcpu-4gb', label: '4 vCPU, 4 GB' },
  { id: 's-4vcpu-8gb', label: '4 vCPU, 8 GB' },
  { id: 's-8vcpu-4gb', label: '8 vCPU, 4 GB' },
  { id: 's-8vcpu-8gb', label: '8 vCPU, 8 GB' },
]

/** Cloud refuses more, and names it reserves (`Create.php`). */
const VARIABLES_MAX = 100

export type CreateSandboxData = {
  sandboxId?: string
  specification: string
  variables: Record<string, string>
}

/**
 * Reads `KEY=value` lines. Returns the variables, or the 1-based line that is
 * not one.
 */
function parseVariables(
  text: string,
): { variables: Record<string, string> } | { line: number } {
  const variables: Record<string, string> = {}
  const lines = text.split('\n')
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].trim()
    if (line === '' || line.startsWith('#')) continue
    const separator = line.indexOf('=')
    const name = separator > 0 ? line.slice(0, separator).trim() : ''
    const valid =
      name !== '' &&
      [...name].every((c) => c === '_' || /[A-Za-z0-9]/.test(c)) &&
      !/[0-9]/.test(name[0]) &&
      !name.toUpperCase().startsWith('SANDBOX_')
    if (!valid) return { line: i + 1 }
    variables[name] = line.slice(separator + 1)
  }
  return { variables }
}

interface CreateSandboxProps {
  projectId: string
  /** The project's organization, for the upgrade note. */
  orgId?: string
  open: boolean
  onOpenChange: (open: boolean) => void
  onCreate: (data: CreateSandboxData) => void
  isLoading?: boolean
}

export function CreateSandbox({
  projectId,
  orgId,
  open,
  onOpenChange,
  onCreate,
  isLoading = false,
}: CreateSandboxProps) {
  const t = useT()
  const { data: specificationsData } = useFunctionSpecifications(
    open ? projectId : null,
    SpecificationType.Runtimes,
  )
  const specifications = useMemo(() => {
    const listed = specificationsData?.specifications ?? []
    const sizes = SANDBOX_SPECIFICATIONS.map((option) => ({
      ...option,
      enabled: listed.find((spec) => spec.slug === option.id)?.enabled,
    }))
    // Until the list loads, or where it lists none of them, offer the smallest size,
    // which every plan has. The API refuses any size the plan does not allow.
    if (!sizes.some((size) => size.enabled !== undefined)) {
      return sizes.slice(0, 1)
    }
    return sizes.filter((size) => size.enabled !== undefined)
  }, [specificationsData])
  const allowedSpecifications = specifications.filter(
    isSpecificationAllowedInPlan,
  )
  const [sandboxId, setSandboxId] = useState<string | undefined>(undefined)
  const [specification, setSpecification] = useState(
    SANDBOX_SPECIFICATIONS[0].id,
  )
  const [variablesText, setVariablesText] = useState('')
  const [advancedOpen, setAdvancedOpen] = useState(false)
  const [error, setError] = useState('')

  const resetForm = () => {
    setSandboxId(undefined)
    setSpecification(SANDBOX_SPECIFICATIONS[0].id)
    setVariablesText('')
    setAdvancedOpen(false)
    setError('')
  }

  useEffect(() => {
    if (!open) resetForm()
  }, [open])

  const handleOpenChange = (next: boolean) => {
    if (isLoading) return
    onOpenChange(next)
  }

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault()
    const parsed = parseVariables(variablesText)
    if ('line' in parsed) {
      setAdvancedOpen(true)
      setError(
        `${t('Line')} ${parsed.line}: ${t('Use NAME=value. Names use letters, digits and underscores, cannot start with a digit or SANDBOX_.')}`,
      )
      return
    }
    if (Object.keys(parsed.variables).length > VARIABLES_MAX) {
      setAdvancedOpen(true)
      setError(t('A sandbox takes at most 100 variables.'))
      return
    }
    onCreate({ sandboxId, specification, variables: parsed.variables })
  }

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent className="sm:max-w-lg p-0">
        <DialogHeader className="px-6 pt-6 pb-4 text-start">
          <DialogTitle>{t('Create sandbox')}</DialogTitle>
          <DialogDescription className="text-[13px] mt-2">
            {t(
              'A live workspace you can open a terminal in, run commands in and manage files in. It stops after it has been idle for 15 minutes and keeps its files.',
            )}
          </DialogDescription>
        </DialogHeader>
        <div className="border-t border-border" />

        <form onSubmit={handleSubmit}>
          <div className="px-6 py-4 space-y-4">
            <div className="space-y-2">
              <Label htmlFor="sandbox-size">{t('Size')}</Label>
              <SearchableSelect
                id="sandbox-size"
                value={specification}
                onValueChange={setSpecification}
                items={allowedSpecifications.map((option) => ({
                  value: option.id,
                  label: option.label,
                }))}
                searchPlaceholder={t('Search sizes')}
                emptyMessage={t('No sizes found')}
                disabled={isLoading}
                triggerClassName="w-full"
                listClassName="min-h-0"
              />
              {hasUnavailableSpecifications(specifications) && (
                <SpecificationsUpgradeNote
                  orgId={orgId}
                  analytics="sandbox-spec-upgrade"
                />
              )}
            </div>

            <Collapsible
              open={advancedOpen}
              onOpenChange={setAdvancedOpen}
              className="rounded-lg border border-border"
            >
              <CollapsibleTrigger className="flex w-full items-center justify-between px-3 py-2.5 text-start text-[13px] font-medium">
                {t('Environment variables and ID')}
                <ChevronDown
                  className={`h-4 w-4 text-muted-foreground transition-transform ${advancedOpen ? 'rotate-180' : ''}`}
                />
              </CollapsibleTrigger>
              <CollapsibleContent className="space-y-4 border-t border-border px-3 py-3">
                <div className="space-y-2">
                  <Label htmlFor="sandbox-variables">
                    {t('Environment variables')}
                  </Label>
                  <Textarea
                    id="sandbox-variables"
                    value={variablesText}
                    onChange={(event) => {
                      setVariablesText(event.target.value)
                      if (error) setError('')
                    }}
                    placeholder={'API_URL=https://example.com\nDEBUG=true'}
                    rows={4}
                    className="font-mono text-[12px]"
                    disabled={isLoading}
                  />
                  <p className="text-[12px] text-muted-foreground">
                    {t(
                      'One NAME=value per line. Every command, process and terminal in the sandbox inherits them. They are stored encrypted and never shown again.',
                    )}
                  </p>
                  {error && (
                    <p className="text-[12px] text-destructive">{error}</p>
                  )}
                </div>

                <div className="space-y-2">
                  <Label htmlFor="sandbox-id">{t('Sandbox ID')}</Label>
                  <IdInput
                    id="sandbox-id"
                    value={sandboxId}
                    onChange={setSandboxId}
                    maxLength={36}
                    disabled={isLoading}
                    placeholder={t('Leave blank to auto-generate')}
                  />
                </div>
              </CollapsibleContent>
            </Collapsible>
          </div>

          <div className="px-6 py-4 border-t border-border bg-muted/30 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
            <Button
              type="button"
              variant="outline"
              onClick={() => handleOpenChange(false)}
              disabled={isLoading}
            >
              {t('Cancel')}
            </Button>
            <Button type="submit" disabled={isLoading}>
              {t('Create')}
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}

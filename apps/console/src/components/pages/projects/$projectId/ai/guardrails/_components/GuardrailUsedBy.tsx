import { Link } from '@tanstack/react-router'
import {
  getUsedKinds,
  GUARDRAIL_USER_KINDS,
  isUsageComplete,
  type GuardrailUsage,
  type GuardrailUserKind,
} from '@/lib/ai/guardrail-usage'
import { useI18n } from '@/lib/i18n'
import { useT } from '@/lib/i18n/translate'
import { useAIGuardrailUsage } from '@/lib/react-query/hooks'
import { FormField } from '../../_components/GenerationFormFields'
import { useAIAccess } from '../../_components/use-ai-access'

const KIND_LABELS: Record<
  GuardrailUserKind,
  { title: string; one: string; many: string }
> = {
  apiKeys: { title: 'API keys', one: '1 API key', many: '{count} API keys' },
  functions: {
    title: 'Functions',
    one: '1 function',
    many: '{count} functions',
  },
  sites: { title: 'Sites', one: '1 site', many: '{count} sites' },
}

const NOT_USED = 'No API key, function or site uses this guardrail.'

/** The API keys, functions and sites that have the guardrail, each linked to where it is set. */
export function GuardrailUsedBy({
  projectId,
  guardrailId,
}: {
  projectId: string
  guardrailId: string
}) {
  const t = useT()
  const { isLoading, canSeeApiKeys, canSeeFunctions, canSeeSites } =
    useAIAccess(projectId)
  const readable: Record<GuardrailUserKind, boolean> = {
    apiKeys: canSeeApiKeys,
    functions: canSeeFunctions,
    sites: canSeeSites,
  }
  const usage = useAIGuardrailUsage(
    projectId,
    guardrailId,
    GUARDRAIL_USER_KINDS.filter((kind) => !isLoading && readable[kind]),
  )
  if (!usage) return null

  const used = getUsedKinds(usage)
  // Something that couldn't be read may still use it.
  if (used.length === 0 && !isUsageComplete(usage)) return null

  return (
    <FormField label={t('Used by')}>
      {used.length === 0 ? (
        <p className="text-[13px] text-muted-foreground">{t(NOT_USED)}</p>
      ) : (
        <dl className="divide-y divide-border rounded-lg border border-border text-[13px]">
          {used.map((kind) => {
            const { total, items } = usage[kind]!
            return (
              <div key={kind} className="flex gap-3 px-3 py-2.5">
                <dt className="w-24 shrink-0 text-muted-foreground">
                  {t(KIND_LABELS[kind].title)}
                </dt>
                <dd className="flex min-w-0 flex-1 flex-wrap gap-x-4 gap-y-1">
                  {items.map(({ $id, name }) => (
                    <UserLink
                      key={$id}
                      projectId={projectId}
                      kind={kind}
                      id={$id}
                      name={name}
                    />
                  ))}
                  {total > items.length ? (
                    <span className="text-muted-foreground">
                      {t('+{count} more').replace(
                        '{count}',
                        String(total - items.length),
                      )}
                    </span>
                  ) : null}
                </dd>
              </div>
            )
          })}
        </dl>
      )}
    </FormField>
  )
}

/** Opens the drawer or the settings page the guardrails are set on. */
function UserLink({
  projectId,
  kind,
  id,
  name,
}: {
  projectId: string
  kind: GuardrailUserKind
  id: string
  name: string
}) {
  const className = 'link-neutral max-w-full truncate'
  switch (kind) {
    case 'apiKeys':
      return (
        <Link
          to="/projects/$projectId/api-keys"
          params={{ projectId }}
          search={{ keyId: id }}
          className={className}
        >
          {name}
        </Link>
      )
    case 'functions':
      return (
        <Link
          to="/projects/$projectId/functions/$functionId/settings/executions"
          params={{ projectId, functionId: id }}
          className={className}
        >
          {name}
        </Link>
      )
    case 'sites':
      return (
        <Link
          to="/projects/$projectId/sites/$siteId/settings/build"
          params={{ projectId, siteId: id }}
          className={className}
        >
          {name}
        </Link>
      )
  }
}

/** How many use the guardrail, in one sentence. Nothing unless every kind is known. */
export function GuardrailUsedBySummary({ usage }: { usage: GuardrailUsage }) {
  const t = useT()
  const { language } = useI18n()
  if (!isUsageComplete(usage)) return null

  const counts = getUsedKinds(usage).map((kind) => {
    const { total } = usage[kind]!
    const { one, many } = KIND_LABELS[kind]
    return total === 1 ? t(one) : t(many).replace('{count}', String(total))
  })
  return (
    <span className="mt-2 block text-foreground">
      {counts.length === 0
        ? t(NOT_USED)
        : t('It is used by {list}.').replace(
            '{list}',
            new Intl.ListFormat(language, { type: 'conjunction' }).format(
              counts,
            ),
          )}
    </span>
  )
}

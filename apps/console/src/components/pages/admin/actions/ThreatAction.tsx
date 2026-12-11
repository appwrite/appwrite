import { useState } from 'react'
import { useMutation } from '@tanstack/react-query'
import { ThreatResourceType, ThreatStatus } from '@appwrite.io/console'
import { toast } from 'sonner'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { sdk } from '@/lib/appwrite/sdk'
import { isOneOf, THREAT_RESOURCE_TYPES, THREAT_STATUSES } from '@/lib/admin/labels'
import type { AdminSearch } from '@/lib/admin/search'
import { useAdminRefresh } from '@/lib/react-query/hooks/admin'
import {
  ActionDialog,
  Field,
  OptionSelect,
  Subject,
  toastActionError,
} from './ActionDialog'
import type { ActionTarget } from './BlockActions'

/** Record a threat: `POST /v1/admin/threats`. */
export function ThreatAction({
  search,
  target,
  onClose,
}: {
  search: AdminSearch
  target: ActionTarget
  onClose: () => void
}) {
  const refresh = useAdminRefresh()
  const [projectId, setProjectId] = useState(target.projectId ?? search.projectId ?? '')
  const [resourceType, setResourceType] = useState<ThreatResourceType>(
    isOneOf(search.resourceType, THREAT_RESOURCE_TYPES)
      ? search.resourceType
      : ThreatResourceType.Projects,
  )
  const isProject = resourceType === ThreatResourceType.Projects
  const [resourceId, setResourceId] = useState(search.resourceId ?? '')
  const [description, setDescription] = useState(search.description ?? '')
  const [status, setStatus] = useState<ThreatStatus>(
    isOneOf(search.status, THREAT_STATUSES) ? search.status : ThreatStatus.Open,
  )
  const effectiveResourceId = isProject ? projectId.trim() : resourceId.trim()

  const mutation = useMutation({
    mutationFn: () =>
      sdk.forAdmin().createThreat({
        projectId: projectId.trim(),
        resourceType,
        resourceId: effectiveResourceId,
        description: description.trim() || undefined,
        status,
      }),
    onSuccess: async () => {
      toast.success('Threat recorded')
      await refresh()
      onClose()
    },
    onError: toastActionError,
  })

  return (
    <ActionDialog
      title="Record threat"
      description="Adds the resource to the threat queue. Recording it does not block anything; block it separately."
      confirmLabel="Record"
      pending={mutation.isPending}
      disabled={!projectId.trim() || !effectiveResourceId}
      onConfirm={() => mutation.mutate()}
      onClose={onClose}
      share={{
        ...search,
        action: 'threat',
        projectId: target.projectId ? search.projectId : projectId,
        resourceType,
        resourceId: isProject ? undefined : resourceId,
        description,
      }}
    >
      {target.projectId ? (
        <Subject label="Project">{target.projectId}</Subject>
      ) : (
        <Field label="Project ID" htmlFor="threat-project">
          <Input
            id="threat-project"
            value={projectId}
            onChange={(e) => setProjectId(e.target.value)}
            className="h-9 font-mono text-[13px]"
            autoFocus
          />
        </Field>
      )}
      <Field label="Resource type" htmlFor="threat-type">
        <OptionSelect
          id="threat-type"
          value={resourceType}
          onChange={setResourceType}
          options={THREAT_RESOURCE_TYPES}
        />
      </Field>
      {isProject ? null : (
        <Field label="Resource ID" htmlFor="threat-resource">
          <Input
            id="threat-resource"
            value={resourceId}
            onChange={(e) => setResourceId(e.target.value)}
            className="h-9 font-mono text-[13px]"
          />
        </Field>
      )}
      <Field label="Status" htmlFor="threat-status">
        <OptionSelect id="threat-status" value={status} onChange={setStatus} options={THREAT_STATUSES} />
      </Field>
      <Field label="Description" htmlFor="threat-description">
        <Textarea
          id="threat-description"
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          rows={3}
          className="text-[13px]"
          placeholder="What was found, and where it was reported"
        />
      </Field>
    </ActionDialog>
  )
}

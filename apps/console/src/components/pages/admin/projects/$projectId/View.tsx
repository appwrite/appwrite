import { useEffect, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useNavigate } from '@tanstack/react-router'
import { ProjectResourceType, type Models } from '@appwrite.io/console'
import {
  Boxes,
  ChevronRight,
  DatabaseZap,
  Eye,
  RefreshCcw,
  ShieldAlert,
  ShieldBan,
  ShieldCheck,
} from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { projectBlockState, resourceBlockState } from '@/lib/admin/blocks'
import { PROJECT_SECTIONS, recordAdminEntity } from '@/lib/admin/entities'
import {
  isResourceKind,
  RESOURCE_KINDS,
  TOP_LEVEL_RESOURCE_KINDS,
  type ResourceKind,
  type ResourceRow,
} from '@/lib/admin/resources'
import { useDebouncedValue } from '@/lib/hooks/useDebouncedValue'
import {
  adminOrganizationActorsQueryOptions,
  adminOrganizationProjectQueryOptions,
  adminProjectOrganizationQueryOptions,
  adminProjectResourcesQueryOptions,
} from '@/lib/react-query/hooks/admin'
import { cn } from '@/lib/utils'
import { AdminTable, useAdminPaging, type AdminColumn } from '../../_components/AdminTable'
import { BlocksTable } from '../../_components/BlocksTable'
import {
  BlockedBadge,
  EntityLink,
  Facts,
  Panel,
  RESOURCE_ICONS,
  Stacked,
  StatusBadge,
  useAdminNames,
  When,
} from '../../_components/Cells'
import type { AdminMenu, AdminMenuItem } from '../../_components/RowMenu'
import { EntityShell, SectionPane, type EntityAction } from '../../_components/EntityShell'
import { SearchFilter } from '../../_components/Filters'
import { PANE_BUTTON_CLASSNAME, PaneToolbar } from '../../_components/Pane'
import { ThreatsTable } from '../../_components/ThreatsTable'
import { useAdminSearch } from '../../_components/use-admin-search'

const SECTIONS = PROJECT_SECTIONS

const CACHEABLE = new Set<string>(Object.values(ProjectResourceType))

/**
 * A project. The Admin API has no route for one project, so it is found
 * among its organization's projects: `?organizationId=`, else the one a
 * threat on the project names, else the operator enters it.
 */
export function View({ projectId }: { projectId: string }) {
  const navigate = useNavigate()
  const { search, setSearch } = useAdminSearch()
  const fromThreat = useQuery({
    ...adminProjectOrganizationQueryOptions(projectId),
    enabled: !search.organizationId,
  })
  const organizationId = search.organizationId || fromThreat.data || undefined
  const project = useQuery(adminOrganizationProjectQueryOptions(organizationId, projectId))
  const actors = useQuery(adminOrganizationActorsQueryOptions(organizationId ?? ''))
  const p = project.data ?? undefined
  const section = SECTIONS.some((s) => s.id === search.section) ? search.section! : 'overview'
  const blocked = (p?.blocks?.length ?? 0) > 0
  const owner = actors.data?.[0]

  useEffect(() => {
    if (!p) return
    recordAdminEntity({
      kind: 'project',
      id: p.$id,
      name: p.name || undefined,
      detail: p.region?.toUpperCase(),
      organizationId: p.teamId,
    })
  }, [p])

  const openAsOwner = owner
    ? () =>
        void navigate({
          to: '/impersonate/$userId',
          params: { userId: owner.userId },
          search: { redirect: `/projects/${projectId}` },
        })
    : undefined

  const actions: EntityAction[] = [
    { action: 'threat', label: 'Record threat', icon: ShieldAlert },
    { action: 'cache', label: 'Purge cache', icon: DatabaseZap, fields: { value: 'project' } },
    { action: 'aggregate', label: 'Recalculate usage', icon: RefreshCcw },
    ...(openAsOwner ? [{ label: 'Open Console as owner', icon: Eye, onSelect: openAsOwner }] : []),
    ...(blocked ? [{ action: 'unblock' as const, label: 'Remove blocks', icon: ShieldCheck }] : []),
    {
      action: 'block',
      label: 'Block project',
      icon: ShieldBan,
      destructive: true,
      fields: { resourceType: 'projects' },
    },
  ]

  const needsOrganization = !organizationId && !fromThreat.isPending

  return (
    <EntityShell
      entity={{
        kind: 'project',
        id: projectId,
        name: p?.name || undefined,
        organizationId,
      }}
      badges={
        <>
          {p?.region ? <Badge variant="outline" className="uppercase">{p.region}</Badge> : null}
          <BlockedBadge state={projectBlockState(p?.blocks)} />
          {p?.status && p.status !== 'active' ? (
            <Badge variant="warning" className="capitalize">{p.status}</Badge>
          ) : null}
        </>
      }
      sections={SECTIONS.map((s) => ({
        ...s,
        count: s.id === 'blocks' && p ? p.blocks?.length ?? 0 : undefined,
      }))}
      section={section}
      actions={actions}
    >
      {section === 'blocks' ? (
        <SectionPane title="Blocks">
          <BlocksTable filters={{ projectId }} hideProject />
        </SectionPane>
      ) : section === 'threats' ? (
        <SectionPane title="Threats">
          <ThreatsTable filters={{ projectId }} hide={['project']} />
        </SectionPane>
      ) : needsOrganization ? (
        <SectionPane title={section === 'resources' ? 'Resources' : 'Overview'}>
          <OrganizationPrompt onSubmit={(id) => setSearch({ organizationId: id })} />
        </SectionPane>
      ) : project.isSuccess && !p ? (
        <SectionPane title="Project">
          <p className="m-4 rounded-lg border border-border bg-muted/30 px-4 py-3 text-[13px] text-muted-foreground">
            Organization {organizationId} has no project {projectId}. Check the IDs, or clear the
            organization to look it up again.
          </p>
        </SectionPane>
      ) : section === 'resources' ? (
        <Resources
          projectId={projectId}
          region={p?.region}
          blocks={p?.blocks}
          actors={actors.data ?? []}
          actorsPending={actors.isPending}
        />
      ) : (
        <SectionPane
          title="Overview"
          actions={
            openAsOwner ? (
              <Button size="sm" variant="outline" className={PANE_BUTTON_CLASSNAME} onClick={openAsOwner}>
                Open Console as owner
              </Button>
            ) : undefined
          }
        >
          {p ? <Overview project={p} owner={owner} ownerPending={actors.isPending} /> : <p className="p-4 text-[13px] text-muted-foreground">Loading</p>}
        </SectionPane>
      )}
    </EntityShell>
  )
}

function OrganizationPrompt({ onSubmit }: { onSubmit: (organizationId: string) => void }) {
  const [value, setValue] = useState('')
  return (
    <form
      className="m-4 max-w-md space-y-3 rounded-xl border border-border bg-card/50 p-5"
      onSubmit={(event) => {
        event.preventDefault()
        if (value.trim()) onSubmit(value.trim())
      }}
    >
      <div className="space-y-1">
        <p className="text-[14px] font-semibold text-foreground">Which organization owns this project?</p>
        <p className="text-[13px] text-muted-foreground">
          The Admin API finds a project through its organization. Blocks and threats work without
          one.
        </p>
      </div>
      <div className="flex gap-2">
        <Input
          value={value}
          onChange={(event) => setValue(event.target.value)}
          placeholder="Organization ID"
          className="h-9 font-mono text-[13px]"
          autoFocus
        />
        <Button type="submit" size="sm" className="h-9 text-[13px]" disabled={!value.trim()}>
          Open
        </Button>
      </div>
    </form>
  )
}

function Overview({
  project: p,
  owner,
  ownerPending,
}: {
  project: Models.Project
  owner: Models.Membership | undefined
  ownerPending: boolean
}) {
  const names = useAdminNames({
    organizations: [p.teamId],
    users: [owner?.userId],
    projects: [{ organizationId: p.teamId, projectId: p.parentId }],
  })
  return (
    <div className="space-y-4 p-4">
      <Panel title="Project">
        <Facts
          facts={[
            { label: 'Name', value: p.name || null },
            {
              label: 'Organization',
              value: (
                <EntityLink
                  entity={{
                    kind: 'organization',
                    id: p.teamId,
                    name: names.organization(p.teamId),
                    blocked: names.blocked.organization(p.teamId),
                  }}
                />
              ),
            },
            {
              label: 'Owner',
              loading: ownerPending,
              value: owner ? (
                <EntityLink
                  entity={{
                    kind: 'user',
                    id: owner.userId,
                    name: owner.userName || owner.userEmail || undefined,
                    blocked: names.blocked.user(owner.userId),
                  }}
                />
              ) : null,
            },
            { label: 'Region', value: p.region ? p.region.toUpperCase() : null },
            { label: 'Status', value: <StatusBadge status={p.status || 'active'} /> },
            {
              label: 'Environment of',
              value: p.parentId ? (
                <EntityLink
                  entity={{
                    kind: 'project',
                    id: p.parentId,
                    name: names.project(p.parentId),
                    organizationId: p.teamId,
                    blocked: names.blocked.project(p.parentId),
                  }}
                />
              ) : null,
            },
            { label: 'Labels', value: p.labels?.length ? p.labels.join(', ') : null },
            { label: 'Created', value: <When date={p.$createdAt} /> },
            { label: 'Console visit', value: <When date={p.consoleAccessedAt} /> },
            { label: 'Last SDK ping', value: p.pingedAt ? <When date={p.pingedAt} /> : null },
            { label: 'MCP visit', value: p.mcpAccessedAt ? <When date={p.mcpAccessedAt} /> : null },
            { label: 'Custom SMTP', value: p.smtpEnabled ? 'On' : 'Off' },
          ]}
        />
      </Panel>
      {p.blocks?.length ? (
        <Panel title="Active blocks" description="Set by operators; the Blocks section manages them.">
          <ul className="space-y-1 text-[13px]">
            {p.blocks.map((block, index) => (
              <li key={index} className="flex items-center gap-2">
                <StatusBadge status={block.mode || 'full'} />
                <span className="capitalize">{block.resourceType}</span>
                {block.resourceId ? (
                  <span className="font-mono text-[12px] text-muted-foreground">{block.resourceId}</span>
                ) : null}
              </li>
            ))}
          </ul>
        </Panel>
      ) : null}
    </div>
  )
}

/**
 * The project's own resources, listed as one of the organization's members.
 * Every kind maps to the Admin actions it supports: block, threat, cache.
 */
function Resources({
  projectId,
  region,
  blocks,
  actors,
  actorsPending,
}: {
  projectId: string
  region: string | undefined
  /** The project's blocks, from its record: rows they cover show it. */
  blocks: Models.Project['blocks'] | undefined
  actors: Models.Membership[]
  actorsPending: boolean
}) {
  const { search, setSearch, openAction } = useAdminSearch()
  const kind: ResourceKind = isResourceKind(search.kind) && !RESOURCE_KINDS[search.kind].isChild
    ? search.kind
    : 'functions'
  const config = RESOURCE_KINDS[kind]
  const parentId = config.child ? search.parentId : undefined
  const shown = parentId && config.child ? config.child : kind
  const shownConfig = RESOURCE_KINDS[shown]
  const actorId = actors.some((a) => a.userId === search.actor) ? search.actor : actors[0]?.userId
  const actor = actors.find((a) => a.userId === actorId)

  const [draft, setDraft] = useState('')
  const term = useDebouncedValue(draft.trim(), 200)
  useEffect(() => setDraft(''), [kind, parentId])

  const [paging, setPaging] = useAdminPaging([kind, parentId, term, actorId])
  const query = useQuery(
    adminProjectResourcesQueryOptions({ projectId, region, actorId, kind, parentId, search: term, paging }),
  )

  const columns: AdminColumn<ResourceRow>[] = [
    {
      key: 'name',
      header: shownConfig.noun.charAt(0).toUpperCase() + shownConfig.noun.slice(1),
      cell: (r) => (
        <Stacked
          primary={r.name}
          secondary={r.name !== r.$id ? r.$id : undefined}
          className="max-w-[320px]"
        />
      ),
    },
    { key: 'detail', header: 'Detail', cell: (r) => <span className="text-[13px] text-muted-foreground">{r.detail || '—'}</span> },
    {
      key: 'status',
      header: 'Status',
      cell: (r) => {
        const block = shownConfig.blockType
          ? resourceBlockState(blocks, shownConfig.blockType, r.$id)
          : undefined
        if (block) return <BlockedBadge state={block} />
        return r.status ? <StatusBadge status={r.status} /> : <span className="text-muted-foreground">—</span>
      },
    },
    { key: 'created', header: 'Created', cell: (r) => <When date={r.createdAt} /> },
  ]

  return (
    <SectionPane
      title={
        <span className="flex min-w-0 items-center gap-1.5">
          <button
            type="button"
            className={cn('cursor-pointer uppercase', parentId ? 'hover:text-foreground' : 'text-foreground')}
            onClick={() => setSearch({ parentId: undefined })}
          >
            {config.label}
          </button>
          {parentId ? (
            <>
              <ChevronRight className="h-3.5 w-3.5 shrink-0" />
              <span className="truncate font-mono normal-case text-foreground">{parentId}</span>
              <ChevronRight className="h-3.5 w-3.5 shrink-0" />
              <span className="text-foreground">{shownConfig.label}</span>
            </>
          ) : null}
        </span>
      }
      actions={
        actors.length > 0 ? (
          <Select value={actorId} onValueChange={(value) => setSearch({ actor: value })}>
            <SelectTrigger className="h-8 w-auto max-w-[260px] gap-2 text-[13px]" aria-label="Acting as">
              <span className="text-muted-foreground">As:</span>
              <SelectValue />
            </SelectTrigger>
            <SelectContent align="end">
              {actors.map((a) => (
                <SelectItem key={a.userId} value={a.userId} className="text-[13px]">
                  {a.userName || a.userEmail || a.userId}
                  <span className="ms-1.5 text-muted-foreground capitalize">{a.roles.join(', ')}</span>
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        ) : undefined
      }
      toolbar={
        <>
          <div className="flex items-center gap-1 overflow-x-auto border-b border-border px-4">
            {TOP_LEVEL_RESOURCE_KINDS.map((item) => (
              <button
                key={item}
                type="button"
                onClick={() => setSearch({ kind: item, parentId: undefined }, { replace: false })}
                className={cn(
                  '-mb-px shrink-0 cursor-pointer border-b-2 px-2.5 py-2 text-[13px] transition-colors',
                  item === kind
                    ? 'border-foreground font-medium text-foreground'
                    : 'border-transparent text-muted-foreground hover:text-foreground',
                )}
              >
                {RESOURCE_KINDS[item].label}
              </button>
            ))}
          </div>
          <PaneToolbar onReload={() => void query.refetch()} isReloading={query.isFetching}>
            <SearchFilter
              value={draft}
              onChange={setDraft}
              placeholder={`Search ${shownConfig.label.toLowerCase()}`}
            />
            {shownConfig.blockType && !parentId ? (
              <Button
                size="sm"
                variant="outline"
                className="h-8 text-[13px]"
                onClick={() => openAction('block', { resourceType: shownConfig.blockType })}
              >
                Block all {shownConfig.label.toLowerCase()}
              </Button>
            ) : null}
          </PaneToolbar>
        </>
      }
    >
      {actorsPending ? (
        <p className="p-4 text-[13px] text-muted-foreground">Finding a member to act as</p>
      ) : !actor ? (
        <p className="m-4 rounded-lg border border-border bg-muted/30 px-4 py-3 text-[13px] text-muted-foreground">
          This organization has no confirmed member to list resources as.
        </p>
      ) : (
        <AdminTable
          query={query}
          paging={paging}
          onPagingChange={setPaging}
          itemLabel={shownConfig.label.toLowerCase()}
          emptyIcon={Boxes}
          columns={columns}
          emptyTitle={term ? `No ${shownConfig.label.toLowerCase()} match` : `No ${shownConfig.label.toLowerCase()}`}
          onRowClick={
            !parentId && config.child
              ? (r) => setSearch({ parentId: r.$id }, { replace: false })
              : undefined
          }
          rowMenu={(r) =>
            resourceMenu(shown, r, {
              openAction,
              openChild:
                !parentId && config.child
                  ? () => setSearch({ parentId: r.$id }, { replace: false })
                  : undefined,
            })
          }
        />
      )}
    </SectionPane>
  )
}

/** A resource row's menu: its child list, then what staff can do to it. */
function resourceMenu(
  kind: ResourceKind,
  row: ResourceRow,
  {
    openAction,
    openChild,
  }: {
    openAction: ReturnType<typeof useAdminSearch>['openAction']
    openChild?: () => void
  },
): AdminMenu {
  const config = RESOURCE_KINDS[kind]
  const child = config.child
  const actions: AdminMenuItem[] = []
  if (config.threatType) {
    const resourceType = config.threatType
    actions.push({
      label: 'Record threat',
      icon: ShieldAlert,
      onSelect: () => openAction('threat', { resourceType, resourceId: row.$id }),
    })
  }
  if (CACHEABLE.has(kind)) {
    actions.push({
      label: 'Purge cache',
      icon: DatabaseZap,
      onSelect: () =>
        openAction('cache', { value: 'project-resource', resourceType: kind, resourceId: row.$id }),
    })
  }
  const blockType = config.blockType
  if (blockType) {
    actions.push({
      label: 'Remove blocks',
      icon: ShieldCheck,
      onSelect: () => openAction('unblock', { resourceType: blockType, resourceId: row.$id }),
    })
  }
  return {
    noun: config.noun,
    tabs:
      child && openChild
        ? [{ label: RESOURCE_KINDS[child].label, icon: RESOURCE_ICONS[child] ?? Boxes, onSelect: openChild }]
        : undefined,
    actions,
    copy: { id: row.$id, name: row.name || undefined },
    last: blockType
      ? [
          {
            label: `Block ${config.noun}`,
            icon: ShieldBan,
            onSelect: () => openAction('block', { resourceType: blockType, resourceId: row.$id }),
          },
        ]
      : undefined,
  }
}

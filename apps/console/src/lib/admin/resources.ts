import { BlockResourceType, Query, ThreatResourceType } from '@appwrite.io/console'
import type { ProjectSdk } from '@/lib/appwrite/sdk'

/**
 * Project resources the Admin panel lists through `sdk.forProjectAs`, and how
 * each maps to the Admin API: a block resource type, a threat resource type,
 * or both. Kinds with `child` open into their own resources (a bucket's
 * files, a function's deployments).
 */
export type ResourceKind =
  | 'databases'
  | 'functions'
  | 'sites'
  | 'buckets'
  | 'users'
  | 'topics'
  | 'providers'
  | 'messages'
  | 'deployments'
  | 'files'
  | 'subscribers'

export type ResourceRow = {
  $id: string
  name: string
  detail?: string
  status?: string
  createdAt?: string
}

type ListArgs = {
  search: string
  /** 1-based page and its size. */
  page: number
  limit: number
  /** The parent resource for child kinds; `parentKind` says which. */
  parentId?: string
  parentKind?: ResourceKind
}

export type ResourceKindConfig = {
  label: string
  /** Singular, for buttons and dialogs. */
  noun: string
  blockType?: BlockResourceType
  threatType?: ThreatResourceType
  child?: ResourceKind
  /** Child kinds are not listed on their own. */
  isChild?: boolean
  list: (
    sdk: ProjectSdk,
    args: ListArgs,
  ) => Promise<{ rows: ResourceRow[]; total: number }>
}

function queries({ page, limit }: Pick<ListArgs, 'page' | 'limit'>) {
  return [Query.limit(limit), Query.offset((page - 1) * limit)]
}

function searchParam(search: string) {
  return search.trim() || undefined
}

export const RESOURCE_KINDS: Record<ResourceKind, ResourceKindConfig> = {
  databases: {
    label: 'Databases',
    noun: 'database',
    blockType: BlockResourceType.Databases,
    threatType: ThreatResourceType.Databases,
    list: async (sdk, { search, page, limit }) => {
      const r = await sdk.tablesDB.list({
        queries: queries({ page, limit }),
        search: searchParam(search),
      })
      return {
        total: r.total,
        rows: r.databases.map((d) => ({
          $id: d.$id,
          name: d.name,
          detail: d.type,
          status: d.enabled === false ? 'disabled' : undefined,
          createdAt: d.$createdAt,
        })),
      }
    },
  },
  functions: {
    label: 'Functions',
    noun: 'function',
    blockType: BlockResourceType.Functions,
    threatType: ThreatResourceType.Functions,
    child: 'deployments',
    list: async (sdk, { search, page, limit }) => {
      const r = await sdk.functions.list({
        queries: queries({ page, limit }),
        search: searchParam(search),
      })
      return {
        total: r.total,
        rows: r.functions.map((f) => ({
          $id: f.$id,
          name: f.name,
          detail: f.runtime,
          status: f.enabled === false ? 'disabled' : undefined,
          createdAt: f.$createdAt,
        })),
      }
    },
  },
  sites: {
    label: 'Sites',
    noun: 'site',
    blockType: BlockResourceType.Sites,
    threatType: ThreatResourceType.Sites,
    child: 'deployments',
    list: async (sdk, { search, page, limit }) => {
      const r = await sdk.sites.list({
        queries: queries({ page, limit }),
        search: searchParam(search),
      })
      return {
        total: r.total,
        rows: r.sites.map((s) => ({
          $id: s.$id,
          name: s.name,
          detail: s.framework,
          status: s.enabled === false ? 'disabled' : undefined,
          createdAt: s.$createdAt,
        })),
      }
    },
  },
  buckets: {
    label: 'Buckets',
    noun: 'bucket',
    blockType: BlockResourceType.Buckets,
    threatType: ThreatResourceType.Buckets,
    child: 'files',
    list: async (sdk, { search, page, limit }) => {
      const r = await sdk.storage.listBuckets({
        queries: queries({ page, limit }),
        search: searchParam(search),
      })
      return {
        total: r.total,
        rows: r.buckets.map((b) => ({
          $id: b.$id,
          name: b.name,
          status: b.enabled === false ? 'disabled' : undefined,
          createdAt: b.$createdAt,
        })),
      }
    },
  },
  users: {
    label: 'Users',
    noun: 'user',
    threatType: ThreatResourceType.Users,
    list: async (sdk, { search, page, limit }) => {
      const r = await sdk.users.list({
        queries: queries({ page, limit }),
        search: searchParam(search),
      })
      return {
        total: r.total,
        rows: r.users.map((u) => ({
          $id: u.$id,
          name: u.name || u.email || u.phone || u.$id,
          detail: u.name ? u.email || u.phone : undefined,
          status: u.status === false ? 'blocked' : undefined,
          createdAt: u.$createdAt,
        })),
      }
    },
  },
  topics: {
    label: 'Topics',
    noun: 'topic',
    blockType: BlockResourceType.Topics,
    child: 'subscribers',
    list: async (sdk, { search, page, limit }) => {
      const r = await sdk.messaging.listTopics({
        queries: queries({ page, limit }),
        search: searchParam(search),
      })
      return {
        total: r.total,
        rows: r.topics.map((t) => ({
          $id: t.$id,
          name: t.name,
          createdAt: t.$createdAt,
        })),
      }
    },
  },
  providers: {
    label: 'Providers',
    noun: 'provider',
    blockType: BlockResourceType.Providers,
    list: async (sdk, { search, page, limit }) => {
      const r = await sdk.messaging.listProviders({
        queries: queries({ page, limit }),
        search: searchParam(search),
      })
      return {
        total: r.total,
        rows: r.providers.map((p) => ({
          $id: p.$id,
          name: p.name,
          detail: `${p.type} · ${p.provider}`,
          status: p.enabled === false ? 'disabled' : undefined,
          createdAt: p.$createdAt,
        })),
      }
    },
  },
  messages: {
    label: 'Messages',
    noun: 'message',
    blockType: BlockResourceType.Messages,
    list: async (sdk, { search, page, limit }) => {
      const r = await sdk.messaging.listMessages({
        queries: queries({ page, limit }),
        search: searchParam(search),
      })
      return {
        total: r.total,
        rows: r.messages.map((m) => ({
          $id: m.$id,
          name: m.$id,
          detail: m.providerType,
          status: m.status,
          createdAt: m.$createdAt,
        })),
      }
    },
  },
  deployments: {
    label: 'Deployments',
    noun: 'deployment',
    threatType: ThreatResourceType.Deployments,
    isChild: true,
    list: async (sdk, { search, page, limit, parentId, parentKind }) => {
      const args = { queries: queries({ page, limit }), search: searchParam(search) }
      const r =
        parentKind === 'sites'
          ? await sdk.sites.listDeployments({ siteId: parentId!, ...args })
          : await sdk.functions.listDeployments({
              functionId: parentId!,
              ...args,
            })
      return {
        total: r.total,
        rows: r.deployments.map((d) => ({
          $id: d.$id,
          name: d.$id,
          detail: d.type,
          status: d.status,
          createdAt: d.$createdAt,
        })),
      }
    },
  },
  files: {
    label: 'Files',
    noun: 'file',
    threatType: ThreatResourceType.Files,
    isChild: true,
    list: async (sdk, { search, page, limit, parentId }) => {
      const r = await sdk.storage.listFiles({
        bucketId: parentId!,
        queries: queries({ page, limit }),
        search: searchParam(search),
      })
      return {
        total: r.total,
        rows: r.files.map((f) => ({
          $id: f.$id,
          name: f.name,
          detail: f.mimeType,
          createdAt: f.$createdAt,
        })),
      }
    },
  },
  subscribers: {
    label: 'Subscribers',
    noun: 'subscriber',
    blockType: BlockResourceType.Subscribers,
    isChild: true,
    list: async (sdk, { search, page, limit, parentId }) => {
      const r = await sdk.messaging.listSubscribers({
        topicId: parentId!,
        queries: queries({ page, limit }),
        search: searchParam(search),
      })
      return {
        total: r.total,
        rows: r.subscribers.map((s) => ({
          $id: s.$id,
          name: s.target?.name || s.target?.identifier || s.$id,
          detail: s.target?.providerType,
          createdAt: s.$createdAt,
        })),
      }
    },
  },
}

export const TOP_LEVEL_RESOURCE_KINDS = (
  Object.keys(RESOURCE_KINDS) as ResourceKind[]
).filter((kind) => !RESOURCE_KINDS[kind].isChild)

export function isResourceKind(value: unknown): value is ResourceKind {
  return typeof value === 'string' && value in RESOURCE_KINDS
}

/**
 * The listable kind behind a block or threat resource type, such as
 * `sites`. Child kinds (files, deployments, subscribers) need their parent,
 * so they have none.
 */
export function resourceKindOf(type: string | undefined): ResourceKind | undefined {
  if (!type) return undefined
  return TOP_LEVEL_RESOURCE_KINDS.find(
    (kind) => RESOURCE_KINDS[kind].blockType === type || RESOURCE_KINDS[kind].threatType === type,
  )
}

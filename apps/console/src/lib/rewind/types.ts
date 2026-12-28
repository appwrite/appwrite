export type RewindMilestoneKind =
  | 'created'
  | 'web'
  | 'mobile'
  | 'table'
  | 'key'
  | 'user'
  | 'bucket'
  | 'function'
  | 'deploy'

export interface RewindMilestone {
  kind: RewindMilestoneKind
  at: Date
}

export type RewindProductId =
  | 'auth'
  | 'databases'
  | 'storage'
  | 'functions'
  | 'sites'
  | 'messaging'
  | 'realtime'

export interface RewindDay {
  date: Date
  total: number
}

/** Part of the project's own traffic, in whole percent. */
export interface RewindShare<Id extends string> {
  id: Id
  percent: number
}

export interface RewindUserMark {
  count: number
  at: Date
}

export interface RewindProject {
  id: string
  name: string
  createdAt: Date
  /** Whether this is their first project, or their team's when they have none. */
  isFirst: boolean
  /** In an organization they created. */
  isOwn: boolean
  /** More than one person works in its organization. */
  isShared: boolean
  /** Created from Rewind itself, so there is nothing in it yet. */
  isNew?: boolean
  /** Data center code, such as `fra`. Null when self-hosted. */
  region: string | null
  /** Oldest first. The first entry is always the project itself. */
  milestones: RewindMilestone[]
  /** Every product with traffic or something set up in it. */
  products: RewindProductId[]
  /** Traffic by product, biggest first. Empty when there was none. */
  split: RewindShare<RewindProductId>[]
  hasDomain: boolean
  hasGit: boolean
  /** At least 30 days, oldest first, for as long as the plan keeps usage. */
  days: RewindDay[]
  /** Traffic by country code, biggest first. */
  countries: RewindShare<string>[]
  users: number
  /** When the app reached its 10th, 100th and 1,000th user. */
  userMarks: RewindUserMark[]
}

export interface RewindShips {
  /** Days with a finished deployment, oldest first. */
  days: RewindDay[]
  /** Free plans drop old deployments after 90 days, so those show a quarter. */
  isRecent: boolean
  /** Teammates could have deployed on these days too. */
  isShared: boolean
}

export interface RewindPlace {
  /** Null when only the country is known. */
  at: [number, number] | null
  country: string
}

export interface RewindData {
  /** Changes whenever the person behind the data changes. */
  id: string
  name: string
  today: Date
  joined: Date
  consoleDays: number | null
  isTeam: boolean
  /** On Pro or a bigger plan. */
  isPaid: boolean
  hasTeammates: boolean
  home: RewindPlace | null
  /** Countries they are signed in to the Console from. */
  sessionCountries: string[]
  /** First AI agent connected over MCP, and the project it happened in. */
  agent: {
    at: Date
    project: string
    createdAt: Date
    /** A teammate could have done it. */
    isShared: boolean
  } | null
  /** First time the CLI was installed. */
  cli: { at: Date; isShared: boolean } | null
  project: RewindProject | null
  ships: RewindShips
  initTicket: boolean
  passkey: boolean
  phone: boolean
}

/** What the story needs to start. Deployments follow on their own. */
export type RewindStoryData = Omit<RewindData, 'ships'>

export type RewindSlideId =
  | 'opening'
  | 'arrival'
  | 'tenure'
  | 'steps'
  | 'products'
  | 'agents'
  | 'days'
  | 'ships'
  | 'world'
  | 'next'
  | 'quest'
  | 'blueprint'
  | 'start'
  | 'card'

export type RewindGoalId = 'launch' | 'users' | 'auth' | 'agent'

export type RewindAppId =
  | 'mobile'
  | 'saas'
  | 'store'
  | 'chat'
  | 'assistant'
  | 'internal'

export type RewindTone = 'ink' | 'gold' | 'platinum' | 'blueprint'

export type RewindTierId = 'founder' | 'vip' | 'builder' | 'blueprint'

/** The kind of builder their own habits point to. */
export type RewindTypeId =
  | 'shipper'
  | 'data'
  | 'people'
  | 'logic'
  | 'agent'
  | 'global'
  | 'starter'
  | 'planner'

export type RewindStampId =
  | RewindProductId
  | 'agent'
  | 'speed'
  | 'domain'
  | 'git'
  | 'peak'
  | 'shipper'
  | 'streak'
  | 'global'
  | 'users'
  | 'og'
  | 'init'
  | 'team'
  | 'phone'
  | 'traveler'
  | 'passkey'
  | 'goal'

/** Parts of the card that can be left off the image. */
export type RewindShowId = 'name' | 'project' | 'numbers' | 'stack' | 'stamps'

export type RewindFormatId = 'card' | 'story' | 'landscape'

/** What someone picks while they watch. */
export interface RewindChoices {
  goal: RewindGoalId | null
  app: RewindAppId
  framework: string
  /** Null until they change the default pick. */
  stamps: RewindStampId[] | null
  show: Record<RewindShowId, boolean>
  format: RewindFormatId
}

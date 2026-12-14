/**
 * Choices shown in the onboarding flow: community actions (step 1), how the
 * account heard about Appwrite (step 2), and role and what they build (step 3).
 * Labels are English source strings; wrap them with `t()` where rendered.
 */

import {
  AtSign,
  BookOpen,
  Bot,
  Briefcase,
  Building2,
  CalendarDays,
  Globe,
  GraduationCap,
  LayoutDashboard,
  Megaphone,
  MessageCircle,
  MessageSquare,
  MessagesSquare,
  MoreHorizontal,
  PanelsTopLeft,
  Rocket,
  Search,
  Server,
  ShoppingCart,
  Smartphone,
  SquareTerminal,
  User,
  Users,
  Wrench,
  type LucideIcon,
} from 'lucide-react'
import type { ComponentType, SVGProps } from 'react'
import { DiscordBrandIcon } from '@/lib/community/DiscordBrandIcon'
import { GitHubBrandIcon } from '@/lib/community/GitHubBrandIcon'
import { LinkedInBrandIcon } from '@/lib/community/LinkedInBrandIcon'
import { XBrandIcon } from '@/lib/community/XBrandIcon'
import { YouTubeBrandIcon } from '@/lib/community/YouTubeBrandIcon'
import { MARKETING_SOCIAL_STATS } from '@/lib/marketing/social-stats'

export type OnboardingIcon = LucideIcon | ComponentType<SVGProps<SVGSVGElement>>

export type OnboardingCommunityActionId =
  | 'github'
  | 'discord'
  | 'x'
  | 'linkedin'
  | 'youtube'

export type OnboardingCommunityAction = {
  id: OnboardingCommunityActionId
  title: string
  /** May contain `{count}`, replaced with `count` after translation. */
  description: string
  count?: string
  href: string
  /** Shown on the card before it is opened. */
  cta: string
  /** Shown once the card was opened. */
  done: string
  icon: OnboardingIcon
}

export const ONBOARDING_COMMUNITY_ACTIONS: OnboardingCommunityAction[] = [
  {
    id: 'github',
    title: 'Star us on GitHub',
    description: 'Join {count} developers who starred the open source code.',
    count: `${MARKETING_SOCIAL_STATS.github.stat}+`,
    href: MARKETING_SOCIAL_STATS.github.link,
    cta: 'Star',
    done: 'Starred',
    icon: GitHubBrandIcon,
  },
  {
    id: 'discord',
    title: 'Join our Discord',
    description: 'Get help and meet {count} developers building with Appwrite.',
    count: MARKETING_SOCIAL_STATS.discord.stat,
    href: MARKETING_SOCIAL_STATS.discord.link,
    cta: 'Join',
    done: 'Joined',
    icon: DiscordBrandIcon,
  },
  {
    id: 'x',
    title: 'Follow us on X',
    description: 'Launches, tips, and product news for {count} followers.',
    count: MARKETING_SOCIAL_STATS.twitter.stat,
    href: MARKETING_SOCIAL_STATS.twitter.link,
    cta: 'Follow',
    done: 'Following',
    icon: XBrandIcon,
  },
  {
    id: 'linkedin',
    title: 'Follow us on LinkedIn',
    description: 'Company news, events, and open roles.',
    href: 'https://www.linkedin.com/company/appwrite/',
    cta: 'Follow',
    done: 'Following',
    icon: LinkedInBrandIcon,
  },
  {
    id: 'youtube',
    title: 'Subscribe on YouTube',
    description: 'Tutorials, launches, and demos for {count} subscribers.',
    count: MARKETING_SOCIAL_STATS.youtube.stat,
    href: MARKETING_SOCIAL_STATS.youtube.link,
    cta: 'Subscribe',
    done: 'Subscribed',
    icon: YouTubeBrandIcon,
  },
]

export function isOnboardingCommunityActionId(
  value: unknown,
): value is OnboardingCommunityActionId {
  return ONBOARDING_COMMUNITY_ACTIONS.some((action) => action.id === value)
}

// ---------------------------------------------------------------------------
// Steps 2 and 3: answers
// ---------------------------------------------------------------------------

export type OnboardingOption = {
  id: string
  label: string
  icon: OnboardingIcon
  /** Ask for the prompt that surfaced Appwrite. */
  askPrompt?: boolean
  /** Ask the person to name it. */
  askDetail?: boolean
}

export const ONBOARDING_SOURCES: OnboardingOption[] = [
  { id: 'search', label: 'Search engine (Google, Bing)', icon: Search },
  {
    id: 'ai-assistant',
    label: 'AI assistant (ChatGPT, Claude, Perplexity)',
    icon: MessageSquare,
    askPrompt: true,
  },
  {
    id: 'coding-agent',
    label: 'Coding agent (Claude Code, Codex, Grok Build)',
    icon: SquareTerminal,
    askPrompt: true,
  },
  { id: 'content', label: 'Blog, docs, or tutorial', icon: BookOpen },
  { id: 'github', label: 'GitHub', icon: GitHubBrandIcon },
  { id: 'discord', label: 'Discord', icon: DiscordBrandIcon },
  { id: 'social', label: 'Social media (X, LinkedIn, Reddit)', icon: AtSign },
  { id: 'youtube', label: 'YouTube', icon: YouTubeBrandIcon },
  { id: 'friend', label: 'Friend or colleague', icon: Users },
  { id: 'event', label: 'Event or hackathon', icon: CalendarDays },
  { id: 'ad', label: 'An ad', icon: Megaphone },
  { id: 'other', label: 'Other', icon: MessageCircle, askDetail: true },
]

/**
 * Who they build for: one question, answers that do not overlap, in the
 * order Pro organizations break down (personal, startups, companies,
 * agencies), then school. Experience and AI use are asked elsewhere (the
 * connect step's agent or SDK path).
 */
export const ONBOARDING_ROLES: OnboardingOption[] = [
  { id: 'personal', label: 'My own projects', icon: User },
  { id: 'startup', label: 'A startup', icon: Rocket },
  { id: 'company', label: 'An established company', icon: Building2 },
  { id: 'clients', label: 'Clients (agency or freelance)', icon: Briefcase },
  { id: 'school', label: 'School or a course', icon: GraduationCap },
  { id: 'other', label: 'Something else', icon: MessageCircle },
]

/** What they build: the kind of product, plus the platforms it runs on. */
export const ONBOARDING_BUILDING: OnboardingOption[] = [
  { id: 'web', label: 'Web app', icon: Globe },
  { id: 'mobile', label: 'Mobile app', icon: Smartphone },
  { id: 'saas', label: 'SaaS or B2B product', icon: LayoutDashboard },
  { id: 'ai', label: 'AI app or agent', icon: Bot },
  { id: 'internal', label: 'Internal tool or dashboard', icon: Wrench },
  { id: 'website', label: 'Website or landing page', icon: PanelsTopLeft },
  { id: 'ecommerce', label: 'Online store or marketplace', icon: ShoppingCart },
  { id: 'social', label: 'Social or chat app', icon: MessagesSquare },
  { id: 'backend', label: 'Backend for an existing app', icon: Server },
  { id: 'other', label: 'Something else', icon: MoreHorizontal },
]

export function findOnboardingOption(
  options: readonly OnboardingOption[],
  id: string | null | undefined,
): OnboardingOption | undefined {
  return id ? options.find((option) => option.id === id) : undefined
}

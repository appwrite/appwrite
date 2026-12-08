import type { AlternativeId, AlternativeMeta } from '@/lib/alternatives/types'

export const ALTERNATIVE_IDS = [
  'supabase',
  'firebase',
  'vercel',
  'netlify',
  'neon',
  'auth0',
  'convex',
  'cloudinary',
  'clerk',
  'amplify',
  'planetscale',
  'posthog',
  'plausible',
  'mux',
  'coderabbit',
  'copilot',
  'bugbot',
  'greptile',
] as const satisfies readonly AlternativeId[]

/** Month the competitor facts on these pages were last checked against public sources. */
export const ALTERNATIVES_VERIFIED_ON = 'October 2026'

export const ALTERNATIVE_REGISTRY: Record<AlternativeId, AlternativeMeta> = {
  supabase: {
    id: 'supabase',
    name: 'Supabase',
    category: 'Postgres development platform',
    metaTitle: 'Appwrite vs Supabase: an open-source Supabase alternative',
    metaDescription:
      'Compare Appwrite and Supabase. Both are open source. Appwrite adds web hosting, messaging, simple permissions, and functions in 13+ runtimes on one platform.',
    summary: 'Hosting, messaging, and permissions without SQL policies.',
    tone: 'purple',
    secondaryTone: 'mint',
  },
  firebase: {
    id: 'firebase',
    name: 'Firebase',
    category: 'App development platform',
    metaTitle: 'Appwrite vs Firebase: an open-source Firebase alternative',
    metaDescription:
      'Compare Appwrite and Firebase. The same all-in-one backend, open source and self-hostable, with budget caps, readable permissions, and a free migration tool.',
    summary: 'Open source, self-hostable, and a free migration path.',
    tone: 'orange',
    secondaryTone: 'pink',
  },
  vercel: {
    id: 'vercel',
    name: 'Vercel',
    category: 'Frontend cloud',
    metaTitle:
      'Appwrite vs Vercel: a Vercel alternative with the backend built in',
    metaDescription:
      'Compare Appwrite Sites and Vercel. Host Next.js, Nuxt, SvelteKit, and more next to first-party auth, databases, storage, and functions. No per-seat pricing.',
    summary: 'Frontend hosting with the backend in the same project.',
    tone: 'pink',
    secondaryTone: 'mint',
    focusProduct: 'sites',
  },
  netlify: {
    id: 'netlify',
    name: 'Netlify',
    category: 'Web hosting platform',
    metaTitle:
      'Appwrite vs Netlify: hosting with a complete backend in the same project',
    metaDescription:
      'Compare Appwrite Sites and Netlify. Deploy from Git next to first-party auth, databases, storage, functions, realtime, and messaging, with 2TB of bandwidth and no deploy credits.',
    summary: 'Your site and its backend, in one project.',
    tone: 'mint',
    secondaryTone: 'orange',
    focusProduct: 'sites',
  },
  neon: {
    id: 'neon',
    name: 'Neon',
    category: 'Serverless Postgres',
    metaTitle: 'Appwrite vs Neon: managed Postgres plus a complete backend',
    metaDescription:
      'Compare Appwrite and Neon. Managed PostgreSQL with HA replicas and PITR, plus auth, storage, functions, realtime, messaging, and hosting in one open-source platform.',
    summary: 'Postgres plus the whole backend around it.',
    tone: 'purple',
    secondaryTone: 'orange',
    focusProduct: 'postgres',
  },
  auth0: {
    id: 'auth0',
    name: 'Auth0',
    category: 'Identity platform',
    metaTitle: 'Appwrite Auth vs Auth0: an open-source Auth0 alternative',
    metaDescription:
      'Compare Appwrite Auth and Auth0. 75K monthly active users free, 200K on Pro, MFA and password policies included, open source and self-hostable.',
    summary: '3x the free monthly active users and no growth penalty.',
    tone: 'pink',
    secondaryTone: 'purple',
    focusProduct: 'auth',
  },
  convex: {
    id: 'convex',
    name: 'Convex',
    category: 'Reactive TypeScript backend',
    metaTitle: 'Appwrite vs Convex: an open-source Convex alternative',
    metaDescription:
      'Compare Appwrite and Convex. Unlike Convex, Appwrite is fully open source, with first-party auth, realtime on every service, functions in 13+ runtimes, and built-in hosting.',
    summary: 'Actually open source, in any language.',
    tone: 'orange',
    secondaryTone: 'purple',
  },
  cloudinary: {
    id: 'cloudinary',
    name: 'Cloudinary',
    category: 'Media platform',
    metaTitle: 'Appwrite vs Cloudinary: a Cloudinary alternative for app media',
    metaDescription:
      'Compare Appwrite Storage and Cloudinary. Image transformations billed per origin image, 5GB uploads, file permissions, video streaming with Appwrite Videos, and a full open-source backend.',
    summary: 'Pay per origin image, not per variant.',
    tone: 'mint',
    secondaryTone: 'pink',
    focusProduct: 'storage',
  },
  clerk: {
    id: 'clerk',
    name: 'Clerk',
    category: 'User management and authentication',
    metaTitle: 'Appwrite Auth vs Clerk: an open-source Clerk alternative',
    metaDescription:
      'Compare Appwrite Auth and Clerk. 200K monthly active users on Pro, then $3 per 1,000, MFA on every plan, and your users stored next to your data in one open-source backend.',
    summary: 'Users and data in one place, no webhooks to sync.',
    tone: 'purple',
    secondaryTone: 'pink',
    focusProduct: 'auth',
  },
  amplify: {
    id: 'amplify',
    name: 'AWS Amplify',
    category: 'Full-stack framework on AWS',
    metaTitle: 'Appwrite vs AWS Amplify: an open-source Amplify alternative',
    metaDescription:
      'Compare Appwrite and AWS Amplify. One open-source backend with auth, databases, storage, functions, messaging, and hosting, one Console, and one bill instead of a stack of AWS services.',
    summary: 'One project instead of a stack of AWS services.',
    tone: 'orange',
    secondaryTone: 'mint',
  },
  planetscale: {
    id: 'planetscale',
    name: 'PlanetScale',
    category: 'Managed MySQL and Postgres',
    metaTitle:
      'Appwrite vs PlanetScale: managed PostgreSQL and MySQL plus a complete backend',
    metaDescription:
      'Compare Appwrite and PlanetScale. Managed PostgreSQL and MySQL with replicas and PITR, three more database models, a free plan, and auth, storage, functions, and hosting in one open-source project.',
    summary: 'Postgres and MySQL, plus the backend around them.',
    tone: 'mint',
    secondaryTone: 'purple',
    focusProduct: 'postgres',
  },
  posthog: {
    id: 'posthog',
    name: 'PostHog',
    category: 'Product analytics suite',
    metaTitle: 'Appwrite Analytics vs PostHog: a cookieless PostHog alternative',
    metaDescription:
      'Compare Appwrite Analytics and PostHog for web analytics. No cookies, no stored IP addresses, daily-rotating visitor IDs, bot and AI traffic built in, and your backend and hosting in the same project.',
    summary: 'Web analytics that are private by default.',
    tone: 'purple',
    secondaryTone: 'orange',
    focusProduct: 'analytics',
  },
  plausible: {
    id: 'plausible',
    name: 'Plausible',
    category: 'Privacy-friendly web analytics',
    metaTitle: 'Appwrite Analytics vs Plausible: a privacy-first Plausible alternative',
    metaDescription:
      'Compare Appwrite Analytics and Plausible. The same cookieless privacy model, plus a free plan, custom properties on every plan, labeled bot and AI traffic, and analytics next to your hosting and backend.',
    summary: 'Cookieless analytics with a free plan and bots in view.',
    tone: 'purple',
    secondaryTone: 'mint',
    focusProduct: 'analytics',
  },
  mux: {
    id: 'mux',
    name: 'Mux',
    category: 'Video API',
    metaTitle: 'Appwrite Videos vs Mux: video streaming inside your backend',
    metaDescription:
      'Compare Appwrite Videos and Mux. Adaptive HLS, DASH, and CMAF streams from files in Storage, with subtitles, timeline thumbnails, and a built-in player, next to auth, databases, and functions in one open-source backend.',
    summary: 'HLS, DASH, and CMAF next to your users and data.',
    tone: 'pink',
    secondaryTone: 'mint',
    focusProduct: 'videos',
  },
  // AI code review: these four wait for the Appwrite Reviews launch.
  coderabbit: {
    id: 'coderabbit',
    name: 'CodeRabbit',
    category: 'AI code review',
    metaTitle: 'Appwrite Reviews vs CodeRabbit: AI code review from the platform that ships your code',
    metaDescription:
      'Compare Appwrite Reviews and CodeRabbit. AI review on every pull request from the Appwrite project that deploys your Sites and Functions, watches production with Monitors, and pages your phone with Beep, billed in credits instead of seats.',
    summary: 'Reviews from the platform that ships your code.',
    tone: 'mint',
    secondaryTone: 'purple',
    focusProduct: 'reviews',
    launchesWith: 'reviews',
    verifiedOn: 'November 2026',
  },
  copilot: {
    id: 'copilot',
    name: 'GitHub Copilot',
    category: 'AI coding assistant',
    metaTitle: 'Appwrite Reviews vs GitHub Copilot code review: a reviewer for every Git provider',
    metaDescription:
      'Compare Appwrite Reviews and GitHub Copilot code review. Reviews on GitHub, GitLab, and Bitbucket that answer your replies and learn your rules, from the Appwrite project that deploys, hosts, and monitors your app.',
    summary: 'Reviews on every Git provider, next to your deploys.',
    tone: 'purple',
    secondaryTone: 'mint',
    focusProduct: 'reviews',
    launchesWith: 'reviews',
    verifiedOn: 'November 2026',
  },
  bugbot: {
    id: 'bugbot',
    name: 'Cursor Bugbot',
    category: 'AI code review in Cursor',
    metaTitle: 'Appwrite Reviews vs Cursor Bugbot: code review next to a production backend',
    metaDescription:
      'Compare Appwrite Reviews and Cursor Bugbot. AI review on every pull request from the open-source platform that hosts your customer-facing app, with auth, databases, functions, monitors, and on-call pushes in the same project.',
    summary: 'Review, host, and monitor customer-facing apps.',
    tone: 'mint',
    secondaryTone: 'pink',
    focusProduct: 'reviews',
    launchesWith: 'reviews',
    verifiedOn: 'November 2026',
  },
  greptile: {
    id: 'greptile',
    name: 'Greptile',
    category: 'AI code review',
    metaTitle: 'Appwrite Reviews vs Greptile: AI code review from your deploy platform',
    metaDescription:
      'Compare Appwrite Reviews and Greptile. Verified findings, a merge grade, and learnings on every pull request, from the same Appwrite project that deploys, hosts, and monitors your app, with one bill.',
    summary: 'Review in the same project that runs the app.',
    tone: 'orange',
    secondaryTone: 'mint',
    focusProduct: 'reviews',
    launchesWith: 'reviews',
    verifiedOn: 'November 2026',
  },
}

export function isAlternativeId(value: string): value is AlternativeId {
  return (ALTERNATIVE_IDS as readonly string[]).includes(value)
}

/** Resolves `/alternative-to/<id>` and its `.md` twin to a known competitor. */
export function parseAlternativeRouteParam(
  param: string,
): AlternativeId | null {
  const id = param.endsWith('.md') ? param.slice(0, -3) : param
  return isAlternativeId(id) ? id : null
}

export function getAlternativePath(
  id: AlternativeId,
): `/alternative-to/${AlternativeId}` {
  return `/alternative-to/${id}`
}

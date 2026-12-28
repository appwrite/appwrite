import { useEffect, useMemo, useState } from 'react'
import { useQuery } from '@tanstack/react-query'
import { Link } from '@tanstack/react-router'
import { AlertCircle, AlertTriangle, Info } from 'lucide-react'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { useProjectRuntimes } from '@/lib/react-query/hooks/functions'
import {
  lifecycleBanner,
  siteRuntimesQueryOptions,
  type RuntimeWithLifecycle,
} from '@/lib/runtime-lifecycle'
import { useT } from '@/lib/i18n/translate'
import { useLocalizedDateFormat } from '@/lib/i18n/use-localized-date-format'
import { cn } from '@/lib/utils'

const DOCS = {
  functions: 'https://appwrite.io/docs/products/functions/runtimes/lifecycle',
  sites: 'https://appwrite.io/docs/products/sites/runtime-lifecycle',
} as const

const TONES = {
  notice: {
    Icon: Info,
    wrapper: 'bg-muted/40',
    alert: 'border-border bg-transparent',
    icon: 'text-muted-foreground',
    title: 'text-foreground',
    text: 'text-muted-foreground',
  },
  deprecated: {
    Icon: AlertTriangle,
    wrapper: 'bg-amber-500/5',
    alert: 'border-amber-500/30 bg-transparent',
    icon: 'text-amber-500',
    title: 'text-amber-600 dark:text-amber-400',
    text: 'text-amber-600/80 dark:text-amber-400/80',
  },
  frozen: {
    Icon: AlertCircle,
    wrapper: 'bg-red-500/5',
    alert: 'border-red-500/30 bg-transparent',
    icon: 'text-red-500',
    title: 'text-red-600 dark:text-red-400',
    text: 'text-red-600/80 dark:text-red-400/80',
  },
} as const

type Props = {
  projectId: string
  /** The function's `runtime`, or the site's `buildRuntime`. */
  runtime: string | undefined
} & (
  | { resource: 'functions'; functionId: string }
  | { resource: 'sites'; siteId: string }
)

/**
 * Warns on a function or site whose runtime version is nearing or past its
 * end of life, with the dates the server enforces (`stage` and dates from the
 * runtimes list). Renders nothing for a supported version, an unknown one, or
 * a server that reports no lifecycle.
 */
export function RuntimeLifecycleBanner(props: Props) {
  const { projectId, runtime, resource } = props
  const t = useT()
  const { formatDate } = useLocalizedDateFormat()

  const functionRuntimes = useProjectRuntimes(
    resource === 'functions' ? projectId : null,
  )
  const siteRuntimes = useQuery(
    siteRuntimesQueryOptions(resource === 'sites' ? projectId : null),
  )
  const runtimes: RuntimeWithLifecycle[] | undefined =
    resource === 'functions'
      ? (functionRuntimes.data?.runtimes as RuntimeWithLifecycle[] | undefined)
      : siteRuntimes.data

  // Stages start on dates, so a page left open re-evaluates them hourly.
  const [now, setNow] = useState(() => new Date())
  useEffect(() => {
    const timer = setInterval(() => setNow(new Date()), 60 * 60 * 1000)
    return () => clearInterval(timer)
  }, [])

  const banner = useMemo(
    () =>
      lifecycleBanner(
        runtimes?.find((entry) => entry.$id === runtime),
        now,
      ),
    [runtimes, runtime, now],
  )
  if (!banner || !runtime) return null

  const day = (value: Date) => formatDate(value, 'PPP')
  const fill = (text: string, values: Record<string, string>) =>
    Object.entries(values).reduce(
      (result, [key, value]) => result.replace(`{${key}}`, value),
      text,
    )

  let title: string
  const sentences: string[] = []
  switch (banner.kind) {
    case 'notice':
      title = t('Runtime reaching end of life')
      sentences.push(
        fill(t('{runtime} reaches its end of life on {date}.'), {
          runtime,
          date: day(banner.deprecatedAt),
        }),
      )
      if (banner.frozenAt)
        sentences.push(
          fill(t('New builds on it will be refused from {date}.'), {
            date: day(banner.frozenAt),
          }),
        )
      sentences.push(t('Switch to a supported version before then.'))
      break
    case 'deprecated':
      title = t('Runtime deprecated')
      sentences.push(
        fill(t('{runtime} has reached its end of life.'), { runtime }),
      )
      sentences.push(
        banner.frozenAt
          ? fill(t('New builds on it will be refused from {date}.'), {
              date: day(banner.frozenAt),
            })
          : t('New builds on it will be refused once it is frozen.'),
      )
      sentences.push(
        banner.replacement
          ? fill(
              t(
                'Switch to a supported version, such as {replacement}, before then.',
              ),
              { replacement: banner.replacement },
            )
          : t('Switch to a supported version before then.'),
      )
      break
    case 'frozen':
      title = t('Builds paused')
      sentences.push(
        fill(
          t(
            '{runtime} has reached its end of life and is frozen, so new builds on it are refused.',
          ),
          { runtime },
        ),
      )
      sentences.push(
        t(
          'Your active deployment keeps serving. Switch to a supported version to deploy again.',
        ),
      )
      if (banner.migratedAt && banner.replacement)
        sentences.push(
          fill(
            resource === 'sites'
              ? t(
                  'On {date}, Appwrite moves this site to {replacement} and rebuilds it.',
                )
              : t(
                  'On {date}, Appwrite moves this function to {replacement} and rebuilds it.',
                ),
            { date: day(banner.migratedAt), replacement: banner.replacement },
          ),
        )
      break
  }

  const tone = TONES[banner.kind]
  return (
    <div className={cn('border-b border-border', tone.wrapper)}>
      <div className="mx-auto w-full max-w-7xl px-4 py-3 sm:px-6">
        <Alert variant="default" className={tone.alert}>
          <tone.Icon className={cn('h-4 w-4', tone.icon)} />
          <AlertTitle className={cn('text-[13px] font-medium', tone.title)}>
            {title}
          </AlertTitle>
          <AlertDescription className={cn('text-[12px]', tone.text)}>
            <span className="inline">
              {sentences.join(' ')}{' '}
              {props.resource === 'sites' ? (
                <Link
                  to="/projects/$projectId/sites/$siteId/settings/runtime"
                  params={{ projectId, siteId: props.siteId }}
                  className="font-medium underline hover:no-underline inline"
                >
                  {t('Change runtime')}
                </Link>
              ) : (
                <Link
                  to="/projects/$projectId/functions/$functionId/settings/runtime"
                  params={{ projectId, functionId: props.functionId }}
                  className="font-medium underline hover:no-underline inline"
                >
                  {t('Change runtime')}
                </Link>
              )}
              {' · '}
              <a
                href={DOCS[resource]}
                target="_blank"
                rel="noreferrer"
                className="font-medium underline hover:no-underline inline"
              >
                {t('Runtime lifecycle')}
              </a>
            </span>
          </AlertDescription>
        </Alert>
      </div>
    </div>
  )
}

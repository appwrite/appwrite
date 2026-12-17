import { COVER_SCREENSHOT_FRAME_WIDTH } from '@/lib/cover-generator/cover-frame-width'
import {
  COVER_ANNOUNCEMENT_DEFAULTS,
  COVER_API_ENDPOINT_DEFAULTS,
  COVER_BIG_TYPE_DEFAULTS,
  COVER_BLOG_POST_DEFAULTS,
  COVER_CHECKLIST_DEFAULTS,
  COVER_CHECKLIST_ITEMS,
  COVER_CODE_DIFF_DEFAULTS,
  COVER_COUNTDOWN_DEFAULTS,
  COVER_DONUT_CHART_DEFAULTS,
  COVER_EVENT_DEFAULTS,
  COVER_LOGO_MARQUEE_DEFAULTS,
  COVER_METRIC_DELTA_DEFAULTS,
  COVER_NUMBERED_STEPS,
  COVER_NUMBERED_STEPS_DEFAULTS,
  COVER_PODCAST_EPISODE_DEFAULTS,
  COVER_PROFILE_CARD_DEFAULTS,
  COVER_PROGRESS_BAR_DEFAULTS,
  COVER_QUOTE_DEFAULTS,
  COVER_SOCIAL_POST_DEFAULTS,
  COVER_STATS_GRID,
  COVER_STATS_GRID_DEFAULTS,
  COVER_STATUS_PILL_DEFAULTS,
  getCoverChecklistItemKeys,
  getCoverLogoMarqueeIconKeys,
  getCoverMetricTrendKeys,
  getCoverStatLabelKeys,
  getCoverStatValueKeys,
  getCoverStepDescriptionKeys,
  getCoverStepTitleKeys,
  parseCoverApiEndpointMethod,
} from '@/lib/cover-generator/extra-templates/constants'
import { parseCoverBadgeColor } from '@/lib/cover-generator/themes'
import type { CoverExtraTemplateId } from '@/lib/cover-generator/extra-templates/ids'
import {
  formatCoverEyebrow,
  parseBooleanParam,
  parseNumberParam,
  stripCoverTitleSuffix,
} from '@/lib/cover-generator/text-utils'
import type {
  CoverExtraTemplateData,
  CoverMetricDeltaTone,
} from '@/lib/cover-generator/types'

function parseTitle(value: string | null | undefined, fallback: string): string {
  return stripCoverTitleSuffix(value?.trim() || fallback) || fallback
}

function parseOptionalText(value: string | null | undefined): string | undefined {
  const raw = value?.trim()
  if (!raw) return undefined
  return stripCoverTitleSuffix(raw) || undefined
}

function parseCountdownValue(value: string | null, fallback: number): number {
  return parseNumberParam(value, fallback, 0, 99)
}

export function parseCoverExtraTemplateData(
  template: CoverExtraTemplateId,
  searchParams: URLSearchParams,
): CoverExtraTemplateData {
  switch (template) {
    case 'announcement':
      return {
        template,
        badge: searchParams.get('badge')?.trim() || undefined,
        title: parseTitle(searchParams.get('title'), COVER_ANNOUNCEMENT_DEFAULTS.title),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
      }
    case 'big-type':
      return {
        template,
        title: parseTitle(searchParams.get('title'), COVER_BIG_TYPE_DEFAULTS.title),
        gradientTitle: parseBooleanParam(searchParams.get('gradientTitle'), false),
      }
    case 'checklist':
      return {
        template,
        title: parseOptionalText(searchParams.get('title')),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        itemCount: parseNumberParam(
          searchParams.get('itemCount'),
          COVER_CHECKLIST_ITEMS.default,
          COVER_CHECKLIST_ITEMS.min,
          COVER_CHECKLIST_ITEMS.max,
        ),
        ...Object.fromEntries(
          getCoverChecklistItemKeys().map((key, index) => [
            key,
            searchParams.get(key)?.trim() || COVER_CHECKLIST_DEFAULTS.items[index],
          ]),
        ),
      }
    case 'numbered-steps':
      return {
        template,
        eyebrow: formatCoverEyebrow(searchParams.get('eyebrow') ?? undefined),
        title: parseTitle(searchParams.get('title'), COVER_NUMBERED_STEPS_DEFAULTS.title),
        stepCount: parseNumberParam(
          searchParams.get('stepCount'),
          COVER_NUMBERED_STEPS.default,
          COVER_NUMBERED_STEPS.min,
          COVER_NUMBERED_STEPS.max,
        ),
        ...Object.fromEntries(
          getCoverStepTitleKeys().map((key, index) => [
            key,
            searchParams.get(key)?.trim() ||
              COVER_NUMBERED_STEPS_DEFAULTS.stepTitles[index],
          ]),
        ),
        ...Object.fromEntries(
          getCoverStepDescriptionKeys().map((key, index) => [
            key,
            searchParams.get(key)?.trim() ||
              COVER_NUMBERED_STEPS_DEFAULTS.stepDescriptions[index],
          ]),
        ),
      }
    case 'api-endpoint':
      return {
        template,
        title: parseOptionalText(searchParams.get('title')),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        method: parseCoverApiEndpointMethod(searchParams.get('method')),
        path:
          searchParams.get('path')?.trim() || COVER_API_ENDPOINT_DEFAULTS.path,
        status: searchParams.get('status')?.trim() || undefined,
        frameWidthPercent: parseNumberParam(
          searchParams.get('frameWidthPercent'),
          COVER_API_ENDPOINT_DEFAULTS.frameWidthPercent,
          COVER_SCREENSHOT_FRAME_WIDTH.minPercent,
          COVER_SCREENSHOT_FRAME_WIDTH.maxPercent,
        ),
      }
    case 'code-diff':
      return {
        template,
        title: parseOptionalText(searchParams.get('title')),
        fileName:
          searchParams.get('fileName')?.trim() || COVER_CODE_DIFF_DEFAULTS.fileName,
        code: (() => {
          const raw = searchParams.get('code')
          return raw && raw.trim().length > 0 ? raw : COVER_CODE_DIFF_DEFAULTS.code
        })(),
        frameWidthPercent: parseNumberParam(
          searchParams.get('frameWidthPercent'),
          COVER_CODE_DIFF_DEFAULTS.frameWidthPercent,
          COVER_SCREENSHOT_FRAME_WIDTH.minPercent,
          COVER_SCREENSHOT_FRAME_WIDTH.maxPercent,
        ),
      }
    case 'status-pill':
      return {
        template,
        eyebrow: formatCoverEyebrow(searchParams.get('eyebrow') ?? undefined),
        status:
          searchParams.get('status')?.trim() || COVER_STATUS_PILL_DEFAULTS.status,
        title: parseTitle(searchParams.get('title'), COVER_STATUS_PILL_DEFAULTS.title),
      }
    case 'countdown':
      return {
        template,
        eyebrow: formatCoverEyebrow(searchParams.get('eyebrow') ?? undefined),
        title: parseTitle(searchParams.get('title'), COVER_COUNTDOWN_DEFAULTS.title),
        days: parseCountdownValue(searchParams.get('days'), COVER_COUNTDOWN_DEFAULTS.days),
        hours: parseCountdownValue(searchParams.get('hours'), COVER_COUNTDOWN_DEFAULTS.hours),
        minutes: parseCountdownValue(
          searchParams.get('minutes'),
          COVER_COUNTDOWN_DEFAULTS.minutes,
        ),
        seconds: parseCountdownValue(
          searchParams.get('seconds'),
          COVER_COUNTDOWN_DEFAULTS.seconds,
        ),
        dateLabel: searchParams.get('dateLabel')?.trim() || undefined,
      }
    case 'logo-marquee':
      return {
        template,
        title: parseOptionalText(searchParams.get('title')),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        ...Object.fromEntries(
          getCoverLogoMarqueeIconKeys().map((key, index) => [
            key,
            searchParams.get(key)?.trim() ||
              COVER_LOGO_MARQUEE_DEFAULTS.icons[index],
          ]),
        ),
      }
    case 'stats-grid':
      return {
        template,
        title: parseOptionalText(searchParams.get('title')),
        statCount: parseNumberParam(
          searchParams.get('statCount'),
          COVER_STATS_GRID.default,
          COVER_STATS_GRID.min,
          COVER_STATS_GRID.max,
        ),
        ...Object.fromEntries(
          getCoverStatValueKeys().map((key, index) => [
            key,
            searchParams.get(key)?.trim() || COVER_STATS_GRID_DEFAULTS.values[index],
          ]),
        ),
        ...Object.fromEntries(
          getCoverStatLabelKeys().map((key, index) => [
            key,
            searchParams.get(key)?.trim() || COVER_STATS_GRID_DEFAULTS.labels[index],
          ]),
        ),
      }
    case 'metric-delta':
      return {
        template,
        label: searchParams.get('label')?.trim() || undefined,
        value:
          searchParams.get('value')?.trim() || COVER_METRIC_DELTA_DEFAULTS.value,
        delta: searchParams.get('delta')?.trim() || undefined,
        deltaTone: (searchParams.get('deltaTone')?.trim().toLowerCase() === 'down'
          ? 'down'
          : 'up') as CoverMetricDeltaTone,
        ...Object.fromEntries(
          getCoverMetricTrendKeys().map((key, index) => [
            key,
            parseNumberParam(
              searchParams.get(key),
              COVER_METRIC_DELTA_DEFAULTS.trend[index] ?? 50,
              0,
              100,
            ),
          ]),
        ),
      }
    case 'donut-chart':
      return {
        template,
        title: parseOptionalText(searchParams.get('title')),
        subtitle: searchParams.get('subtitle')?.trim() || undefined,
        percent: parseNumberParam(
          searchParams.get('percent'),
          COVER_DONUT_CHART_DEFAULTS.percent,
          0,
          100,
        ),
        centerLabel: searchParams.get('centerLabel')?.trim() || undefined,
        color: parseCoverBadgeColor(searchParams.get('color')),
      }
    case 'progress-bar':
      return {
        template,
        title: parseOptionalText(searchParams.get('title')),
        percent: parseNumberParam(
          searchParams.get('percent'),
          COVER_PROGRESS_BAR_DEFAULTS.percent,
          0,
          100,
        ),
        label: searchParams.get('label')?.trim() || undefined,
        color: parseCoverBadgeColor(searchParams.get('color')),
      }
    case 'quote':
      return {
        template,
        quote: searchParams.get('quote')?.trim() || COVER_QUOTE_DEFAULTS.quote,
        authorName: searchParams.get('authorName')?.trim() || undefined,
        authorRole: searchParams.get('authorRole')?.trim() || undefined,
        avatar: searchParams.get('avatar')?.trim() || undefined,
      }
    case 'blog-post':
      return {
        template,
        category: formatCoverEyebrow(searchParams.get('category') ?? undefined),
        title: parseTitle(searchParams.get('title'), COVER_BLOG_POST_DEFAULTS.title),
        authorName: searchParams.get('authorName')?.trim() || undefined,
        avatar: searchParams.get('avatar')?.trim() || undefined,
        date: searchParams.get('date')?.trim() || undefined,
        readTime: searchParams.get('readTime')?.trim() || undefined,
      }
    case 'podcast-episode':
      return {
        template,
        episode: searchParams.get('episode')?.trim() || undefined,
        title: parseTitle(
          searchParams.get('title'),
          COVER_PODCAST_EPISODE_DEFAULTS.title,
        ),
        duration: searchParams.get('duration')?.trim() || undefined,
        host: searchParams.get('host')?.trim() || undefined,
      }
    case 'event':
      return {
        template,
        month:
          searchParams.get('month')?.trim().toUpperCase() ||
          COVER_EVENT_DEFAULTS.month,
        day: searchParams.get('day')?.trim() || COVER_EVENT_DEFAULTS.day,
        title: parseTitle(searchParams.get('title'), COVER_EVENT_DEFAULTS.title),
        location: searchParams.get('location')?.trim() || undefined,
        cta: searchParams.get('cta')?.trim() || undefined,
      }
    case 'profile-card':
      return {
        template,
        avatar: searchParams.get('avatar')?.trim() || undefined,
        name: searchParams.get('name')?.trim() || COVER_PROFILE_CARD_DEFAULTS.name,
        role: searchParams.get('role')?.trim() || undefined,
        handle: searchParams.get('handle')?.trim() || undefined,
      }
    case 'social-post':
      return {
        template,
        avatar: searchParams.get('avatar')?.trim() || undefined,
        name: searchParams.get('name')?.trim() || COVER_SOCIAL_POST_DEFAULTS.name,
        handle: searchParams.get('handle')?.trim() || undefined,
        time: searchParams.get('time')?.trim() || undefined,
        text: searchParams.get('text')?.trim() || COVER_SOCIAL_POST_DEFAULTS.text,
        likes: searchParams.get('likes')?.trim() || undefined,
        comments: searchParams.get('comments')?.trim() || undefined,
      }
  }
}

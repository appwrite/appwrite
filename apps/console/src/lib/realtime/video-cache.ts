/**
 * Merge Videos worker realtime payloads into React Query caches.
 *
 * The worker publishes raw documents (not response models) on:
 * - `videos.{videoId}.update` (probe metadata and document updates)
 * - `videos.{videoId}.renditions.{renditionId}.update` (encode status/progress)
 * - `videos.{videoId}.captions.{captionId}.update` (caption processing)
 * - `videos.{videoId}.timelines.update` (the video, with `timelineStatus`)
 *
 * Progress ticks arrive often, so payloads are merged by `$id` rather than
 * refetching. Unknown ids (e.g. a rendition created from another tab) fall back
 * to a single list refetch.
 */

import type { QueryClient } from '@tanstack/react-query'
import { videoKeys } from '@/lib/react-query/hooks/videos'

const VIDEO_EVENT = /^videos\.([^.*]+)\.update$/
const RENDITION_EVENT = /^videos\.([^.*]+)\.renditions\.([^.*]+)\.[a-z]+$/
const CAPTION_EVENT = /^videos\.([^.*]+)\.captions\.([^.*]+)\.[a-z]+$/

export function isVideoRealtimeSignal(events: string[]): boolean {
  return events.some((e) => e.startsWith('videos.'))
}

/** Video id of a `videos.{videoId}.timelines.update` event, if any. */
function timelineVideoId(events: string[]): string | null {
  for (const event of events) {
    const [service, videoId, resource, action, ...rest] = event.split('.')
    if (
      rest.length === 0 &&
      service === 'videos' &&
      resource === 'timelines' &&
      action === 'update' &&
      videoId &&
      videoId !== '*'
    ) {
      return videoId
    }
  }
  return null
}

function mergeVideo(
  queryClient: QueryClient,
  projectId: string,
  videoId: string,
  payload: Record<string, unknown>,
): void {
  queryClient.setQueryData(
    videoKeys.detail(projectId, videoId),
    (old: unknown) =>
      old && typeof old === 'object'
        ? { ...(old as Record<string, unknown>), ...payload }
        : old,
  )
  mergeIntoList(queryClient, videoKeys.list(projectId), 'videos', payload)
}

function findMatch(events: string[], pattern: RegExp): RegExpExecArray | null {
  for (const event of events) {
    const match = pattern.exec(event)
    if (match) return match
  }
  return null
}

function mergeIntoList<T extends string>(
  queryClient: QueryClient,
  queryKey: readonly unknown[],
  listField: T,
  payload: Record<string, unknown>,
  remove = false,
): boolean {
  const id = payload.$id
  let merged = false
  queryClient.setQueriesData({ queryKey, exact: false }, (old: unknown) => {
    const data = old as Record<string, unknown> | undefined
    const items = data?.[listField]
    if (!Array.isArray(items)) return old
    const idx = items.findIndex(
      (item) => (item as Record<string, unknown>).$id === id,
    )
    if (idx < 0) return old
    merged = true
    const next = [...items]
    if (remove) {
      next.splice(idx, 1)
      const total = data?.total
      return {
        ...data,
        [listField]: next,
        ...(typeof total === 'number' ? { total: Math.max(0, total - 1) } : {}),
      }
    }
    next[idx] = { ...(next[idx] as Record<string, unknown>), ...payload }
    return { ...data, [listField]: next }
  })
  return merged
}

/** Merge a rendition into `video.renditions` on the get-video cache. */
function mergeNestedOnVideo(
  queryClient: QueryClient,
  projectId: string,
  videoId: string,
  payload: Record<string, unknown>,
  remove = false,
): boolean {
  let merged = false
  queryClient.setQueryData(
    videoKeys.detail(projectId, videoId),
    (old: unknown) => {
      if (!old || typeof old !== 'object') return old
      const video = old as Record<string, unknown>
      const renditions = video.renditions
      if (!Array.isArray(renditions)) return old
      const idx = renditions.findIndex(
        (item) => (item as Record<string, unknown>).$id === payload.$id,
      )
      if (idx < 0) return old
      merged = true
      const next = [...renditions]
      if (remove) {
        next.splice(idx, 1)
      } else {
        next[idx] = { ...(next[idx] as Record<string, unknown>), ...payload }
      }
      return { ...video, renditions: next }
    },
  )
  return merged
}

/**
 * Merge a rendition into JWT/user playback caches: both the top-level
 * `renditions` array and `video.renditions` stay aligned with get video.
 */
function mergeNestedOnUserPlayback(
  queryClient: QueryClient,
  projectId: string,
  videoId: string,
  payload: Record<string, unknown>,
  remove = false,
): boolean {
  let merged = false
  queryClient.setQueriesData(
    {
      queryKey: ['video-user-playback', 'project', projectId, videoId],
      exact: false,
    },
    (old: unknown) => {
      if (!old || typeof old !== 'object') return old
      const data = old as Record<string, unknown>
      const video =
        data.video && typeof data.video === 'object'
          ? (data.video as Record<string, unknown>)
          : null
      const top = Array.isArray(data.renditions) ? data.renditions : null
      const nested =
        video && Array.isArray(video.renditions) ? video.renditions : null
      if (!top && !nested) return old

      const patchList = (items: unknown[]): unknown[] | null => {
        const idx = items.findIndex(
          (item) => (item as Record<string, unknown>).$id === payload.$id,
        )
        if (idx < 0) return null
        const next = [...items]
        if (remove) {
          next.splice(idx, 1)
        } else {
          next[idx] = { ...(next[idx] as Record<string, unknown>), ...payload }
        }
        return next
      }

      const nextTop = top ? patchList(top) : null
      const nextNested = nested ? patchList(nested) : null
      if (!nextTop && !nextNested) return old
      merged = true
      return {
        ...data,
        ...(nextTop ? { renditions: nextTop } : {}),
        ...(video
          ? {
              video: {
                ...video,
                ...(nextNested
                  ? { renditions: nextNested }
                  : nextTop
                    ? { renditions: nextTop }
                    : {}),
              },
            }
          : {}),
      }
    },
  )
  return merged
}

export function handleVideoRealtimeEvents(
  queryClient: QueryClient,
  projectId: string,
  events: string[],
  payload: Record<string, unknown> | null,
): void {
  const rendition = findMatch(events, RENDITION_EVENT)
  if (rendition) {
    const [event, videoId] = rendition
    const remove = event.endsWith('.delete')
    const listKey = videoKeys.renditions(projectId, videoId)
    const detailKey = videoKeys.detail(projectId, videoId)
    const playbackKey = [
      'video-user-playback',
      'project',
      projectId,
      videoId,
    ] as const

    if (!payload?.$id) {
      void queryClient.refetchQueries({ queryKey: listKey })
      void queryClient.refetchQueries({ queryKey: detailKey })
      void queryClient.refetchQueries({ queryKey: playbackKey })
      return
    }

    const listMerged = mergeIntoList(
      queryClient,
      listKey,
      'renditions',
      payload,
      remove,
    )
    const detailMerged = mergeNestedOnVideo(
      queryClient,
      projectId,
      videoId,
      payload,
      remove,
    )
    const playbackMerged = mergeNestedOnUserPlayback(
      queryClient,
      projectId,
      videoId,
      payload,
      remove,
    )
    if (!listMerged) void queryClient.refetchQueries({ queryKey: listKey })
    if (!detailMerged) void queryClient.refetchQueries({ queryKey: detailKey })
    if (!playbackMerged) {
      void queryClient.refetchQueries({ queryKey: playbackKey })
    }
    return
  }

  const caption = findMatch(events, CAPTION_EVENT)
  if (caption) {
    const [event, videoId] = caption
    const key = videoKeys.captions(projectId, videoId)
    const merged = payload?.$id
      ? mergeIntoList(
          queryClient,
          key,
          'captions',
          payload,
          event.endsWith('.delete'),
        )
      : false
    if (!merged) void queryClient.refetchQueries({ queryKey: key })
    return
  }

  const timelineId = timelineVideoId(events)
  if (timelineId) {
    if (payload?.$id) {
      mergeVideo(queryClient, projectId, timelineId, payload)
    } else {
      void queryClient.refetchQueries({
        queryKey: videoKeys.detail(projectId, timelineId),
      })
    }
    if (payload?.timelineStatus === 'ready') {
      void queryClient.invalidateQueries({
        queryKey: videoKeys.timeline(projectId, timelineId),
      })
    }
    return
  }

  const video = findMatch(events, VIDEO_EVENT)
  if (video) {
    const [, videoId] = video
    if (!payload?.$id) {
      void queryClient.refetchQueries({
        queryKey: videoKeys.detail(projectId, videoId),
      })
      return
    }
    mergeVideo(queryClient, projectId, videoId, payload)
  }
}

import { useEffect, useState } from 'react'
import { probeDrmSupport, type DrmSupport } from '@/lib/videos/drm-playback'

/** One probe per codec for the page's lifetime: the browser's answer does not change. */
const probes = new Map<string, Promise<DrmSupport>>()

/**
 * What the browser can decrypt, for a protected video's codec. Null while the
 * browser is asked, and when `enabled` is false.
 */
export function useDrmSupport(
  enabled: boolean,
  codec: string | null,
): DrmSupport | null {
  const [support, setSupport] = useState<DrmSupport | null>(null)

  useEffect(() => {
    if (!enabled) {
      setSupport(null)
      return
    }
    let cancelled = false
    const key = codec ?? ''
    let probe = probes.get(key)
    if (!probe) {
      probe = probeDrmSupport(codec)
      probes.set(key, probe)
    }
    void probe.then((result) => {
      if (!cancelled) setSupport(result)
    })
    return () => {
      cancelled = true
    }
  }, [enabled, codec])

  return enabled ? support : null
}

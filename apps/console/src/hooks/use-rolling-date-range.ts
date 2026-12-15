import { useCallback, useState } from 'react'
import { getUsageDateRangePresetByValue } from '@/lib/usage/usage-date-range-presets'

function resolvePreset(presetId: string | null) {
  const preset = presetId ? getUsageDateRangePresetByValue(presetId) : null
  return { presetId, range: preset?.getRange() }
}

/** Keep query timestamps stable until the preset changes or the chart refreshes. */
export function useRollingDateRange(presetId: string | null) {
  const [selection, setSelection] = useState(() => resolvePreset(presetId))
  if (selection.presetId !== presetId) {
    setSelection(resolvePreset(presetId))
  }

  const refreshRollingDateRange = useCallback(() => {
    setSelection((current) =>
      current.presetId ? resolvePreset(current.presetId) : current,
    )
  }, [])

  return { rollingDateRange: selection.range, refreshRollingDateRange }
}

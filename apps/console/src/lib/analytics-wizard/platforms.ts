export const ANALYTICS_PLATFORMS = [
  'web',
  'flutter',
  'react-native',
  'apple',
  'android',
  'rest',
] as const

export type AnalyticsPlatform = (typeof ANALYTICS_PLATFORMS)[number]

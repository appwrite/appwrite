import type { ProductFeatureContent } from '@/lib/products/features/types'

export const videosProductFeatures: ProductFeatureContent[] = [
  {
    id: 'source',
    title: 'Start from any file in Storage',
    description:
      'Create a video from a file that is already in a Storage bucket. The first encoding job probes codecs, resolution, frame rate, duration, and bitrate, so you never parse media metadata yourself.',
    docsHref: '/docs/products/videos/videos',
    brandLight: 'pink',
  },
  {
    id: 'renditions',
    title: 'Encode an adaptive bitrate ladder',
    description:
      'Start from resolution presets or define your own encoding profiles. Renditions encode in the background and report status and progress until they are ready to stream.',
    docsHref: '/docs/products/videos/profiles',
  },
  {
    id: 'encoding',
    title: 'Encode on CPU, or on dedicated GPUs',
    description:
      'Every plan encodes renditions on CPU in the background. On Enterprise, dedicated GPUs get long and 4K videos ready in a fraction of the time.',
    layout: 'stacked',
    centered: true,
    hideVisual: true,
    wideCompanion: true,
    brandLight: 'orange',
  },
  {
    id: 'outputs',
    title: 'HLS, DASH, and CMAF from one source',
    description:
      'Package each rendition for the players you support. Every output has a master manifest that players follow to the right rendition for each viewer and connection.',
    docsHref: '/docs/products/videos/outputs',
    layout: 'stacked',
    centered: true,
    hideVisual: true,
    wideCompanion: true,
    brandLight: 'teal',
  },
  {
    id: 'subtitles',
    title: 'Subtitles, uploaded or extracted',
    description:
      'Upload WebVTT or SubRip files from Storage, or use the tracks already embedded in the source. Tag each track with a language, choose a default, and players pick it up from the manifest.',
    docsHref: '/docs/products/videos/captions',
  },
  {
    id: 'timeline',
    title: 'Scrubbing thumbnails on the timeline',
    description:
      'Generate sprite sheets with a WebVTT index so viewers see a preview frame while they scrub.',
    docsHref: '/docs/products/videos/timeline',
  },
  {
    id: 'player',
    title: 'Embed a built-in player',
    description:
      'Copy an iframe from the Console and drop the Appwrite player on any page. Set a start time, choose captions, lock a rendition, or leave quality on Auto. The stream is designed for a first frame in under 100 ms.',
    brandLight: 'purple',
  },
  {
    id: 'playback',
    title: 'Use any player on any platform',
    description:
      'Prefer your own player? The same master manifest works with hls.js, Shaka Player, and Video.js on the web, AVPlayer on Apple platforms, ExoPlayer on Android, and the usual Flutter and React Native players.',
    docsHref: '/docs/products/videos/play',
  },
  {
    id: 'performance',
    title: 'Press play, see picture in under 100 ms',
    description:
      'No waiting on the whole file. Manifests are built from metadata held in memory, and every segment comes from the nearest of 120+ CDN PoPs, so picture lands before anyone notices.',
    layout: 'stacked',
    centered: true,
    hideVisual: true,
    wideCompanion: true,
    brandLight: 'teal',
  },
  {
    id: 'inspector',
    title: 'Inspect quality as viewers play',
    description:
      'Pop the inspector out beside any video in the Console. Watch a live experience score for that session, then drill into buffer, bitrate, dropped frames, and diagnostics when a stream misses the sub 100 ms first frame.',
    docsHref: '/docs/products/videos/inspector',
    brandLight: 'pink',
  },
]

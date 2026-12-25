/** A `{% partial file="name.md" /%}` tag; group 1 is the file name. Shared by the renderer and the docs manifest script. */
export const PARTIAL_TAG = /\{%\s*partial\s+file="([^"]+)"\s*\/%\}/g

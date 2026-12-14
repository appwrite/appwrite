/**
 * `accept` value for manual deployment upload inputs.
 *
 * macOS pickers drop the two-part `.tar.gz` extension (Chrome and Safari find no
 * file type for it, Firefox strips it to `targz`), so `.gz` and the gzip MIME
 * types are what keep `code.tar.gz` selectable there (appwrite/appwrite#13635).
 */
export const DEPLOYMENT_ARCHIVE_ACCEPT =
  '.tar.gz,.gz,.tar,application/gzip,application/x-gzip,application/x-tar'

/**
 * The server checks the last extension only and accepts `gz` and `tar`, so
 * `.tar.gz` and `.tar` pass and `.tgz` does not.
 */
export function isDeploymentArchive(file: File): boolean {
  const name = file.name.toLowerCase()
  return name.endsWith('.gz') || name.endsWith('.tar')
}

import { test as base } from './database-flags'
import { env } from '../config/env'
import { E2E_VIEWPORT } from '../config/viewport'
import { newE2ePage } from '../helpers/cookie-banner'
import {
  enableDatabaseFeatureFlags,
  seedDatabaseFeatureFlags,
} from '../helpers/feature-flags'
import {
  createProductDatabaseViaWizard,
  type CreatedProductDatabase,
  type ProductDbKind,
} from '../helpers/product-db'
import {
  createE2eProject,
  deleteE2eProject,
  DATABASE_SUITE_FIXTURE_TIMEOUT_MS,
  type CreatedProject,
} from '../helpers/project-lifecycle'

export type DatabaseSuite = {
  project: CreatedProject
  database: CreatedProductDatabase
}

async function setupDatabaseSuite(
  browser: import('@playwright/test').Browser,
  kind: ProductDbKind,
  namePrefix: string,
  provide: (suite: DatabaseSuite) => Promise<void>,
) {
  if (!env.E2E_ORG_ID) {
    await provide({
      project: { projectId: '', projectName: '' },
      database: { kind, databaseId: '', databaseName: '' },
    })
    return
  }

  const context = await browser.newContext({
    storageState: 'e2e/.auth/auth.json',
    viewport: E2E_VIEWPORT,
    screen: E2E_VIEWPORT,
  })
  await seedDatabaseFeatureFlags(context)
  const page = await newE2ePage(context)

  let project: CreatedProject | undefined
  try {
    await enableDatabaseFeatureFlags(page)
    project = await createE2eProject(page, { namePrefix })
    const database = await createProductDatabaseViaWizard(
      page,
      project.projectId,
      kind,
      { namePrefix },
    )
    await provide({ project, database })
  } finally {
    try {
      if (project?.projectId) {
        await deleteE2eProject(page, project)
      }
    } finally {
      await context.close()
    }
  }
}

export const tablesdbTest = base.extend<
  object,
  { tablesdbSuite: DatabaseSuite }
>({
  tablesdbSuite: [
    async ({ browser }, provide) => {
      await setupDatabaseSuite(browser, 'tablesdb', 'e2e-tdb', provide)
    },
    { scope: 'worker', timeout: DATABASE_SUITE_FIXTURE_TIMEOUT_MS },
  ],
})

export const documentsdbTest = base.extend<
  object,
  { documentsdbSuite: DatabaseSuite }
>({
  documentsdbSuite: [
    async ({ browser }, provide) => {
      await setupDatabaseSuite(browser, 'documentsdb', 'e2e-ddb', provide)
    },
    { scope: 'worker', timeout: DATABASE_SUITE_FIXTURE_TIMEOUT_MS },
  ],
})

export const vectorsdbTest = base.extend<
  object,
  { vectorsdbSuite: DatabaseSuite }
>({
  vectorsdbSuite: [
    async ({ browser }, provide) => {
      await setupDatabaseSuite(browser, 'vectorsdb', 'e2e-vdb', provide)
    },
    { scope: 'worker', timeout: DATABASE_SUITE_FIXTURE_TIMEOUT_MS },
  ],
})

export { expect } from '../fixtures'

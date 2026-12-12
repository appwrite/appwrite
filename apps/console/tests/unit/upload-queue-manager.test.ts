import { afterAll, beforeEach, describe, expect, mock, test } from 'bun:test'
import * as actualSdk from '@/lib/appwrite/sdk'
import * as actualDb from '@/lib/upload-queue/indexeddb'
import { uploadManager } from '@/lib/upload-queue/upload-manager'
import type { UploadItem, UploadProgress } from '@/lib/upload-queue/types'

// Copy the real modules now: the namespace imports are live and point at the mocks once they are set.
const realSdk = { ...actualSdk }
const realDb = { ...actualDb }

let stored: Map<string, UploadItem>
let persistent: boolean
let writesBeforeRefusal: number
let uploaded: File[]

mock.module('@/lib/appwrite/sdk', () => ({
  ...realSdk,
  sdk: {
    forProject: () => ({
      storage: {
        createFile: async ({ file }: { file: File }) => {
          uploaded.push(file)
          return {}
        },
      },
    }),
  },
}))

mock.module('@/lib/upload-queue/indexeddb', () => ({
  ...realDb,
  isUploadPersistenceAvailable: () => persistent,
  saveUploadItem: async (item: UploadItem) => {
    if (!persistent) return
    if (writesBeforeRefusal-- === 0) {
      persistent = false
      return
    }
    // IndexedDB stores a copy: the File read back is not the one the user picked.
    const copy =
      item.fileData instanceof File
        ? new File([item.fileData], item.fileName, { type: item.fileType })
        : item.fileData
    stored.set(item.id, { ...item, fileData: copy })
  },
  getUploadItem: async (id: string) =>
    persistent ? (stored.get(id) ?? null) : null,
  getUploadItems: async (status?: UploadItem['status']) =>
    persistent
      ? [...stored.values()].filter((item) => !status || item.status === status)
      : [],
  deleteUploadItem: async (id: string) => {
    stored.delete(id)
  },
}))

afterAll(() => {
  mock.module('@/lib/appwrite/sdk', () => realSdk)
  mock.module('@/lib/upload-queue/indexeddb', () => realDb)
})

beforeEach(() => {
  stored = new Map()
  persistent = true
  writesBeforeRefusal = Infinity
  uploaded = []
})

function completion(id: string): Promise<UploadProgress> {
  return new Promise((resolve) => {
    uploadManager.onProgress(id, (progress) => {
      if (progress.status === 'completed' || progress.status === 'failed') {
        resolve(progress)
      }
    })
  })
}

describe('upload manager', () => {
  test('uploads the file the user picked', async () => {
    const file = new File(['png'], 'picked.png', { type: 'image/png' })

    const id = await uploadManager.queueUpload('project', 'bucket', file)

    expect((await completion(id)).status).toBe('completed')
    expect(uploaded).toHaveLength(1)
    expect(uploaded[0]).toBe(file)
  })

  test('reads a file restored from IndexedDB into memory before uploading', async () => {
    const restored = new File(['png'], 'restored.png', { type: 'image/png' })
    stored.set('restored', {
      id: 'restored',
      projectId: 'project',
      bucketId: 'bucket',
      fileId: 'file',
      fileName: 'restored.png',
      fileSize: 3,
      fileType: 'image/png',
      fileData: restored,
      status: 'pending',
      progress: 0,
      createdAt: Date.now(),
      updatedAt: Date.now(),
    })
    const done = completion('restored')

    await uploadManager.processQueue()

    expect((await done).status).toBe('completed')
    expect(uploaded).toHaveLength(1)
    expect(uploaded[0]).not.toBe(restored)
    expect(uploaded[0].name).toBe('restored.png')
    expect(await uploaded[0].text()).toBe('png')
  })

  test('keeps an upload when IndexedDB refuses a later write', async () => {
    writesBeforeRefusal = 1
    const file = new File(['png'], 'later.png', { type: 'image/png' })

    const id = await uploadManager.queueUpload('project', 'bucket', file)

    expect((await completion(id)).status).toBe('completed')
    expect(persistent).toBe(false)
    expect((await uploadManager.getUploadStatus(id))?.status).toBe('completed')
  })
})

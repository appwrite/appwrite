import { afterEach, describe, expect, test } from 'bun:test'
import {
  isUploadPersistenceAvailable,
  saveUploadItem,
} from '@/lib/upload-queue/indexeddb'
import type { UploadItem } from '@/lib/upload-queue/types'

const originalIndexedDB = globalThis.indexedDB

function refuseWrites(error: DOMException) {
  const store = {
    put: () => {
      throw error
    },
  }
  const db = { transaction: () => ({ objectStore: () => store }) }
  globalThis.indexedDB = {
    open: () => {
      const request = { result: db } as unknown as IDBOpenDBRequest
      queueMicrotask(() => request.onsuccess?.(new Event('success')))
      return request
    },
  } as unknown as IDBFactory
}

afterEach(() => {
  globalThis.indexedDB = originalIndexedDB
})

describe('upload queue persistence', () => {
  test('falls back to memory when IndexedDB refuses a File', async () => {
    refuseWrites(
      new DOMException(
        'Error preparing Blob/File data to be stored in object store',
        'UnknownError',
      ),
    )
    const item: UploadItem = {
      id: 'upload',
      projectId: 'project',
      bucketId: 'bucket',
      fileId: 'file',
      fileName: 'image.png',
      fileSize: 3,
      fileType: 'image/png',
      fileData: new File(['png'], 'image.png', { type: 'image/png' }),
      status: 'pending',
      progress: 0,
      createdAt: Date.now(),
      updatedAt: Date.now(),
    }

    await expect(saveUploadItem(item)).resolves.toBeUndefined()
    expect(isUploadPersistenceAvailable()).toBe(false)
  })
})

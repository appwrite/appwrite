/**
 * Values every AI snippet shares. A module of its own, with no imports, so
 * the Connect dialog's entries and the per-SDK samples can both use them
 * without importing each other.
 */

/** Stands for the API key in every snippet. A key is shown once, so it is never filled in. */
export const AI_CONNECT_API_KEY_PLACEHOLDER = '<API_KEY>'

/** The model the snippets name until the project's models load. */
export const AI_CONNECT_DEFAULT_MODEL = 'appwrite/gpt-5.2'

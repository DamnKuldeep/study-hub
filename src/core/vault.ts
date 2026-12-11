import { convertFileSrc } from '@tauri-apps/api/core'

/** Address of a stored file, served by the app's own `vault` protocol. */
export const vaultUrl = (hash: string, ext: string) => convertFileSrc(`${hash}.${ext}`, 'vault')

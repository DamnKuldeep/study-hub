// Mirrors the structs in crates/core/src/model.rs. Keep the two in sync.

export interface Folder {
  id: string
  parent_id: string | null
  name: string
  color: string | null
  sort: number
}

export interface FolderNode extends Folder {
  item_count: number
}

export type ItemStatus = 'new' | 'reading' | 'done'

export interface Item {
  id: string
  folder_id: string | null
  kind: string
  title: string
  source: string | null
  blob_hash: string | null
  ext: string | null
  size: number
  status: ItemStatus
  created_at: number
  updated_at: number
  parent_id: string | null
  external_id: string | null
  position: number
  /** Video length in seconds, 0 if unknown. */
  duration: number
  /** Seconds watched up to. */
  progress: number
  /** Playlists only. */
  child_count: number
  child_done: number
  /** Vault hash of the thumbnail picture (a JPEG), once fetched. */
  thumb_hash: string | null
  /** Documents: the last page you finished (you set it). 0 = none. */
  read_to: number
}

export interface Note {
  id: string
  item_id: string
  /** "t:93" = video second, "p:4" = PDF page, null = whole item. */
  anchor: string | null
  body: string
  created_at: number
  updated_at: number
}

export interface CanvasInfo {
  id: string
  item_id: string
  /** "t:93" = video second, "p:4" = PDF page, null = whole item. */
  anchor: string | null
  title: string
  updated_at: number
  /** False until Save is pressed the first time (a draft). */
  saved: boolean
  /** There are edits that haven't been saved yet. */
  dirty: boolean
}

export interface TrashEntry {
  id: string
  kind: string
  name: string
  trashed_at: number
}

export interface BootState {
  configured: boolean
  data_dir: string | null
  suggested_dir: string
}

export type AiMode = 'openrouter' | 'nim' | 'off'

export interface AiStatus {
  mode: AiMode
  openrouter_model: string
  nim_model: string
  vision_model: string
  openrouter_key_saved: boolean
  nim_key_saved: boolean
}

export interface WebService {
  id: string
  name: string
  key_saved: boolean
  allowance: string
  used_today: number
  used_month: number
  state: 'ready' | 'waiting' | 'no key'
  note: string
}

export interface ModelEntry {
  id: string
  name: string
  context: number | null
  vision: boolean
  free: boolean
}

export interface Models {
  list: ModelEntry[]
  suggested: ModelEntry[]
}

/** Pages of a document that have no text of their own (scans). */
export interface ScanInfo {
  total: number
  blank: number[]
}

export interface KnowledgeStatus {
  items: number
  chunks: number
  embedded: number
}

export interface Scope {
  items?: string[]
  folders?: string[]
  tags?: string[]
}

export interface Passage {
  id: number
  item_id: string
  item_title: string
  item_kind: string
  anchor: string
  ord: number
  text: string
  similarity: number | null
  keyword: boolean
}

export interface Chat {
  id: string
  title: string
  scope: Scope
  summary: string
  updated_at: number
}

export interface ChatMessage {
  id: string
  chat_id: string
  ord: number
  role: 'user' | 'assistant'
  content: string
  /** JSON text: { steps, sources, mode }. */
  extra: string
  created_at: number
}

export interface Step {
  id: string
  label: string
  state: 'running' | 'done' | 'failed' | 'skipped'
  detail: string | null
  /** Seconds the step took, once it has ended. */
  secs?: number | null
}

export interface MessageExtra {
  steps?: Step[]
  /** Seconds from the question to the finished answer. */
  secs?: number
  /** sources | general | needs_transcript */
  mode?: string
  /** The video a "needs_transcript" message is about. */
  item?: string | null
}


export interface ChatWithMessages {
  chat: Chat
  messages: ChatMessage[]
}

export interface ScopeInfo {
  items: number
  passages: number
}

export interface AiMessage {
  role: 'system' | 'user' | 'assistant'
  content: string
}

export interface Annotation {
  id: string
  item_id: string
  page: number
  kind: 'highlight' | 'ink' | 'text'
  color: string
  /** JSON string. Highlight: HighlightData. Ink: InkData. Text: TextData. */
  data: string
  comment: string | null
  created_at: number
  updated_at: number
}

/** A typed note placed on the page. x, y, w, h and size are fractions of the page (size: of its width). */
export interface TextData {
  x: number
  y: number
  w: number
  h: number
  size: number
  text: string
}

/** Positions are fractions of the page width/height, so marks survive zooming. */
export interface HighlightData {
  /** [x, y, width, height] per line of selected text. */
  rects: [number, number, number, number][]
  text: string
}
export interface InkData {
  points: [number, number][]
  /** Pen width as a fraction of the page width. */
  width: number
}

/** One search result. `anchor` says where inside the item: "p:12" page, "t:90" second, "l:40" line. */
export interface SearchHit {
  kind: 'item' | 'note' | 'mark' | 'canvas' | 'doc'
  item_id: string
  item_title: string
  item_kind: string
  anchor: string | null
  /** Matched words are wrapped in \u0001 … \u0002. */
  snippet: string
}

/** Where to land when opening an item (from a search result). `nonce` makes each request count as new. */
export interface Focus {
  page?: number
  second?: number
  line?: number
  nonce: number
}

export interface TagCount { name: string; count: number }

/** Narrows a search; anything left out means no limit. */
export interface SearchFilter {
  item_kinds?: string[]
  /** A folder id (includes its subfolders) or "unsorted". */
  folder?: string
  tag?: string
  /** item = titles, note, mark = highlights, canvas, doc = text inside files. */
  parts?: string[]
}

/** A helper program or model the app can download for transcribing. */
export interface ToolState {
  id: string
  name: string
  note: string
  installed: boolean
  /** Already on this computer, not managed by the app. */
  system: boolean
  supported: boolean
  size: number
}

export type TranscriptSource = 'captions' | 'auto-captions' | 'speech'

/** A video or recording and whether it has a transcript yet. */
export interface MediaStatus {
  item_id: string
  title: string
  kind: 'video' | 'media'
  source: TranscriptSource | null
}

export interface TranscriptSegment { start: number; text: string }

export interface Transcript {
  item_id: string
  source: TranscriptSource
  lang: string
  segments: TranscriptSegment[]
  created_at: number
}

/** A video in a YouTube playlist, as offered for choosing. */
export interface VideoChoice { external_id: string; title: string; duration: number }
export interface YoutubePreview { kind: 'video' | 'playlist'; title: string; videos: VideoChoice[] }
export interface PlaylistCandidates { fresh: VideoChoice[]; skipped: VideoChoice[] }

export interface BackupManifest { format: string; created: number; items: number; files: number; bytes: number; schema: number }
export interface Restored { kept_old: string | null; manifest: BackupManifest }
export interface StorageReport { files: number; library: number; index: number }

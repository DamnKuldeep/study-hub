use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Folder {
    pub id: String,
    pub parent_id: Option<String>,
    pub name: String,
    pub color: Option<String>,
    pub sort: i64,
}

/// A folder plus how many live items sit directly inside it.
#[derive(Debug, Clone, Serialize)]
pub struct FolderNode {
    #[serde(flatten)]
    pub folder: Folder,
    pub item_count: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Pdf,
    Code,
    Text,
    Html,
    Image,
    Office,
    Video,
    /// An audio or video file stored in the library (as opposed to a YouTube video).
    Media,
    Playlist,
    Other,
}

impl ItemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Code => "code",
            Self::Text => "text",
            Self::Html => "html",
            Self::Image => "image",
            Self::Office => "office",
            Self::Video => "video",
            Self::Media => "media",
            Self::Playlist => "playlist",
            Self::Other => "other",
        }
    }

    /// Pick a kind from a file extension (lowercase, no dot).
    pub fn from_ext(ext: &str) -> Self {
        match ext {
            "pdf" => Self::Pdf,
            "md" | "markdown" | "txt" | "rst" => Self::Text,
            "html" | "htm" => Self::Html,
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "bmp" => Self::Image,
            "docx" | "pptx" | "epub" | "xlsx" => Self::Office,
            "mp4" | "m4v" | "mov" | "webm" | "mkv" | "ogv" | "avi" | "mp3" | "wav" | "m4a" | "ogg" | "flac" | "aac" | "opus" => Self::Media,
            "py" | "rs" | "js" | "ts" | "tsx" | "jsx" | "java" | "c" | "cpp" | "h" | "go" | "rb"
            | "sh" | "json" | "yaml" | "yml" | "toml" | "css" | "sql" | "ipynb" | "kt" | "swift" => Self::Code,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub id: String,
    pub folder_id: Option<String>,
    pub kind: String,
    pub title: String,
    pub source: Option<String>,
    pub blob_hash: Option<String>,
    pub ext: Option<String>,
    pub size: i64,
    pub status: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub parent_id: Option<String>,
    pub external_id: Option<String>,
    pub position: i64,
    /// Video length in seconds (0 when unknown).
    pub duration: i64,
    /// Seconds watched up to.
    pub progress: i64,
    /// For a playlist: how many videos it has and how many are done.
    pub child_count: i64,
    pub child_done: i64,
    /// Vault hash of the thumbnail (a JPEG), if one has been fetched.
    pub thumb_hash: Option<String>,
    /// Documents: the last page you have finished (0 = none yet). Set by hand.
    pub read_to: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub id: String,
    pub item_id: String,
    /// Where in the item the note belongs: "t:123" (video second), "p:4" (PDF page), or none.
    pub anchor: Option<String>,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrashEntry {
    pub id: String,
    pub kind: String, // "folder" or the item kind
    pub name: String,
    pub trashed_at: i64,
}

/// A highlight or pen stroke on a PDF page.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Annotation {
    pub id: String,
    pub item_id: String,
    pub page: i64,
    /// "highlight", "ink" or "text".
    pub kind: String,
    pub color: String,
    /// JSON owned by the viewer: highlight {rects, text}; ink {points, width}; text {x, y, w, h, size, text}. Positions are page fractions.
    pub data: String,
    pub comment: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// A drawing's details without its (possibly large) scene.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CanvasInfo {
    pub id: String,
    pub item_id: String,
    pub anchor: Option<String>,
    pub title: String,
    pub updated_at: i64,
    /// False until the user presses Save the first time (a draft).
    pub saved: bool,
    /// There are edits that haven't been saved yet.
    pub dirty: bool,
}

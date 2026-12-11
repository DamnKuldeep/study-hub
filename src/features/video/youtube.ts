// Loads YouTube's player API once and wraps it in a small typed class.

export interface YTPlayer {
  getCurrentTime(): number
  getDuration(): number
  seekTo(seconds: number, allowSeekAhead: boolean): void
  playVideo(): void
  pauseVideo(): void
  getPlayerState(): number
  isMuted(): boolean
  mute(): void
  unMute(): void
  destroy(): void
}

interface YTApi {
  Player: new (el: HTMLElement, opts: unknown) => YTPlayer
}

declare global {
  interface Window {
    YT?: YTApi
    onYouTubeIframeAPIReady?: () => void
  }
}

export const STATE = { ENDED: 0, PLAYING: 1, PAUSED: 2 }

let loading: Promise<YTApi> | null = null

function loadApi(): Promise<YTApi> {
  if (window.YT?.Player) return Promise.resolve(window.YT)
  loading ??= new Promise((resolve, reject) => {
    window.onYouTubeIframeAPIReady = () => resolve(window.YT!)
    const tag = document.createElement('script')
    tag.src = 'https://www.youtube.com/iframe_api'
    tag.onerror = () => {
      loading = null
      reject(new Error('Could not load the YouTube player. Check your internet connection.'))
    }
    document.head.appendChild(tag)
  })
  return loading
}

export interface PlayerEvents {
  onState: (state: number) => void
  onError: (code: number) => void
}

export async function createPlayer(el: HTMLElement, videoId: string, start: number, events: PlayerEvents): Promise<YTPlayer> {
  const yt = await loadApi()
  return new Promise((resolve) => {
    const player: YTPlayer = new yt.Player(el, {
      videoId,
      width: '100%',
      height: '100%',
      playerVars: {
        start: Math.floor(start),
        autoplay: 1,
        rel: 0,
        modestbranding: 1,
        origin: location.origin,
        widget_referrer: location.origin,
      },
      events: {
        onReady: () => resolve(player),
        onStateChange: (e: { data: number }) => events.onState(e.data),
        onError: (e: { data: number }) => events.onError(e.data),
      },
    })
  })
}

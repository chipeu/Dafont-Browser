export type Pack = { id: string; name: string; pageUrl: string; license: string; status: 'queued' | 'downloading' | 'downloaded' | 'installing' | 'installed' | 'error'; error: string | null; downloadedAt: number | null; sha256: string | null; bytes: number; fontCount: number; installedCount: number; downloadTotal: number | null; processedFonts: number };
export type Settings = { theme: 'system' | 'light' | 'dark'; retentionDays: number; adblockEnabled: boolean; smoothScrolling: boolean };
export type Operation = { action: 'download' | 'install'; ids: string[]; completed: number; total: number; errors: number; running: boolean };
export type Snapshot = { packs: Pack[]; settings: Settings; cacheBytes: number; cachePacks: number; operation: Operation | null };

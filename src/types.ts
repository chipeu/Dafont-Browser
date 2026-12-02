export type Pack = { id: string; name: string; pageUrl: string; license: string; status: 'queued' | 'downloading' | 'downloaded' | 'installing' | 'installed' | 'error'; error: string | null; downloadedAt: number | null; sha256: string | null; bytes: number; fontCount: number; installedCount: number; downloadTotal: number | null; installedAt?: number | null; category?: string; processedFonts: number };
export type Settings = { theme: 'system' | 'light' | 'dark'; retentionDays: number; adblockEnabled: boolean; smoothScrolling: boolean };
export type Operation = { action: 'download' | 'install'; ids: string[]; completed: number; total: number; errors: number; running: boolean };
export type Snapshot = { packs: Pack[]; settings: Settings; cacheBytes: number; cachePacks: number; operation: Operation | null; history?: HistoryEntry[]; preferences?: Record<string, FontPreference>; projects?: string[]; installations?: Installation[]; removals?: Removal[] };

export type HistoryEntry = { packId: string; name: string; pageUrl: string; license: string; category: string; firstDownloadedAt: number; downloadedAt: number; installedAt: number | null; bytes: number; fontCount: number; downloads: number };
export type FontPreference = { family: string; favorite: boolean; pinned: boolean; projects: string[]; catalog?: import('./components/catalogue').CatalogFont | null };
export type Installation = { path: string; fullName: string; sha256: string; packId: string; installedAt: number | null };
export type Removal = { id: string; family: string; originalPath: string; backupPath: string | null; removedAt: number; restored: boolean; applied: boolean };
export type FontFaceInfo = { family: string; fullName: string; style: string; postscript: string; weight: number; italic: boolean; index: number };
export type InstalledFont = { id: string; path: string; format: string; scope: string; registeredNames: string[]; faces: FontFaceInfo[]; health: string; issue: string | null; bytes: number; removable: boolean; registered: boolean; fingerprint: string | null; windowsCheck?: string | null };
export type FontScan = { fonts: InstalledFont[]; scannedAt: number; warnings: string[] };

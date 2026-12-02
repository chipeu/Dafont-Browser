import { Progress } from './ui/progress';
import type { Pack, Snapshot } from '../types';
export function packPercent(pack: Pack): number | null {
  if (pack.status === 'installing') return pack.fontCount > 0 ? Math.min(100, pack.processedFonts / pack.fontCount * 100) : null;
  if (pack.status === 'downloading') return pack.downloadTotal && pack.downloadTotal > 0 ? Math.min(100, pack.bytes / pack.downloadTotal * 100) : null;
  return null;
}
export function PackProgress({ pack }: { pack: Pack }) {
  if (pack.status !== 'downloading' && pack.status !== 'installing') return null;
  const value = packPercent(pack);
  const label = pack.status === 'installing' ? `${pack.processedFonts} of ${pack.fontCount} font files` : value === 100 ? 'Checking font files…' : value == null ? `${Math.ceil(pack.bytes / 1024)} KB downloaded` : `${Math.floor(value)}% downloaded`;
  return <div className="pack-progress"><Progress value={value} aria-label={`${pack.name} ${pack.status} progress`} /><span>{label}</span></div>;
}
export function BatchProgress({ data }: { data: Snapshot }) {
  const op = data.operation;
  if (!op || op.total === 0) return null;
  const active = data.packs.filter(p => op.ids.includes(p.id) && p.status === (op.action === 'download' ? 'downloading' : 'installing'));
  const unknown = active.some(p => packPercent(p) == null);
  const fraction = active.reduce((sum, p) => sum + (packPercent(p) ?? 0) / 100, 0);
  const value = !op.running ? 100 : unknown ? null : Math.min(100, (op.completed + fraction) / op.total * 100);
  const label = op.running ? op.action === 'download' ? 'Downloading font packs' : 'Installing fonts' : op.errors > 0 ? `Finished · ${op.errors} failed` : op.action === 'download' ? 'Download complete' : 'Installation complete';
  return <div className="batch-progress" role="status"><div><span>{label}</span><span>{op.completed} / {op.total} packs</span></div><Progress value={value} aria-label={`${op.action === 'download' ? 'Download' : 'Installation'} batch progress`} /></div>;
}

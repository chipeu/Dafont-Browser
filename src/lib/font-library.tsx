import { Heart, Pin } from 'lucide-react';
import { Button } from '../components/ui/button';
import type { FontPreference } from '../types';
export const familyKey = (name: string) => name.normalize('NFKC').toLowerCase().replace(/[^\p{L}\p{N}]/gu, '');
export const dateLabel = (value?: number | null) => value ? new Date(value * 1000).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' }) : 'Unknown';
export function PreferenceButtons({ family, value, onChange }: { family: string; value?: FontPreference; onChange: (patch: { favorite?: boolean; pinned?: boolean }) => void }) {
  return <div className="preference-buttons"><Button variant="ghost" size="icon-sm" aria-label={`Favourite ${family}`} aria-pressed={!!value?.favorite} className={value?.favorite ? 'favorite-active' : ''} onClick={() => onChange({ favorite: !value?.favorite })}><Heart fill={value?.favorite ? 'currentColor' : 'none'} /></Button><Button variant="ghost" size="icon-sm" aria-label={`Pin ${family}`} aria-pressed={!!value?.pinned} className={value?.pinned ? 'pin-active' : ''} onClick={() => onChange({ pinned: !value?.pinned })}><Pin fill={value?.pinned ? 'currentColor' : 'none'} /></Button></div>;
}

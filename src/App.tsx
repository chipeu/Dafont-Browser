import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ArrowDownToLine, ArrowRight, ArrowUpRight, Check, CheckCheck, CircleAlert, Download, FolderArchive, Globe2, HardDriveDownload, Loader2, Monitor, Moon, PackageCheck, Plus, RefreshCw, Settings2, ShieldCheck, ShoppingBag, Sun, Trash2, Type, X } from 'lucide-react';
import { Button } from './components/ui/button';
import { Checkbox } from './components/ui/checkbox';
import { Dialog, DialogContent, DialogTitle } from './components/ui/dialog';
import { Switch } from './components/ui/switch';
import { PackProgress, BatchProgress } from './components/pack-progress';
import { cn } from './lib/utils';
import { Catalogue, type CatalogFont } from './components/catalogue';
import type { Pack, Settings, Snapshot } from './types';

const initial: Snapshot = { packs: [], settings: { theme: 'system', retentionDays: 7, adblockEnabled: true, smoothScrolling: true }, cacheBytes: 0, cachePacks: 0, operation: null };
function bytes(n: number) { return n >= 1048576 ? `${(n / 1048576).toFixed(1)} MB` : n > 0 ? `${Math.ceil(n / 1024)} KB` : '—'; }
const labels: Record<Pack['status'], string> = { queued: 'In collection', downloading: 'Downloading', downloaded: 'Ready to install', installing: 'Installing', installed: 'Installed', error: 'Needs attention' };
function Status({ pack }: { pack: Pack }) {
  const Icon = pack.status === 'installed' ? CheckCheck : pack.status === 'error' ? CircleAlert : ['installing', 'downloading'].includes(pack.status) ? Loader2 : pack.sha256 ? Check : Plus;
  return <span className={cn('status', pack.status === 'error' && 'text-destructive', pack.status === 'installed' && 'status-success')}><Icon className={cn('size-3', ['installing', 'downloading'].includes(pack.status) && 'animate-spin')} />{labels[pack.status]}</span>;
}

export default function App() {
  const [data, setData] = useState(initial);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const known = useRef(new Set<string>());
  const [tab, setTab] = useState<'browse' | 'downloads'>('browse');
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [confirmClear, setConfirmClear] = useState(false);
  const [pending, setBusy] = useState(false);
  const busy = pending || data.operation?.running || false;
  const [blockedRequests, setBlockedRequests] = useState(0);
  const [notice, setNotice] = useState('');
  const [fallbackUrl, setFallbackUrl] = useState<string | null>(null);
  const desktop = isTauri();

  const accept = useCallback((next: Snapshot) => {
    setData(next);
    const addedIds = next.packs.filter(p => !known.current.has(p.id)).map(p => p.id);
    setSelected(previous => {
      const result = new Set([...previous].filter(id => next.packs.some(p => p.id === id)));
      for (const id of addedIds) result.add(id);
      return result;
    });
    known.current = new Set(next.packs.map(p => p.id));
  }, []);

  useEffect(() => {
    if (!desktop) return;
    let disposed = false;
    const unlisteners: (() => void)[] = [];
    const register = async () => {
      const stateOff = await listen<Snapshot>('state-changed', e => accept(e.payload));
      const errorOff = await listen<string>('browser-error', e => setNotice(e.payload));
      const blockOff = await listen<number>('adblock-count', e => setBlockedRequests(e.payload));
      if (disposed) { stateOff(); errorOff(); blockOff(); return; }
      unlisteners.push(stateOff, errorOff, blockOff);
      accept(await invoke<Snapshot>('snapshot'));
    };
    register().catch(e => setNotice(String(e)));
    return () => { disposed = true; unlisteners.forEach(off => off()); };
  }, [accept, desktop]);

  useEffect(() => {
    const media = matchMedia('(prefers-color-scheme: dark)');
    const apply = () => {
      const dark = data.settings.theme === 'dark' || (data.settings.theme === 'system' && media.matches);
      document.documentElement.classList.toggle('dark', dark);
      if (desktop) { getCurrentWindow().setTheme(data.settings.theme === 'system' ? null : data.settings.theme).catch(() => {}); invoke('browser_action', { action: 'theme' }).catch(() => {}); }
    };
    apply(); media.addEventListener('change', apply); return () => media.removeEventListener('change', apply);
  }, [data.settings.theme, desktop]);

  const mutate = async (change: object) => {
    try { accept(await invoke<Snapshot>('change', { change })); } catch (e) { setNotice(String(e)); }
  };
  const run = async (action: 'download' | 'install', ids: string[]) => {
    if (!ids.length || busy) return;
    setBusy(true); setNotice('');
    try { await invoke('run_batch', { action, ids }); } catch (e) { setNotice(String(e)); }
    finally { setBusy(false); }
  };
  const browse = (_action: string, destination?: string) => { setTab('browse'); setFallbackUrl(destination || 'https://www.dafont.com/'); };
  const collect = async (font: CatalogFont) => { accept(await invoke<Snapshot>('collect_font', { font })); };
  const toggle = (id: string) => setSelected(previous => { const next = new Set(previous); if (next.has(id)) next.delete(id); else next.add(id); return next; });
  const chosen = data.packs.filter(p => selected.has(p.id));
  const toDownload = chosen.filter(p => !p.sha256).map(p => p.id);
  const toInstall = chosen.filter(p => p.sha256 && p.status !== 'installed').map(p => p.id);
  const readyCount = data.packs.filter(p => p.sha256).length;
  const cacheBytes = data.cacheBytes;
  const allSelected = data.packs.length > 0 && selected.size === data.packs.length;
  const updateSettings = (patch: Partial<Settings>) => mutate({ type: 'settings', settings: { ...data.settings, ...patch } });

  return <div className="app-shell">
    <header className="app-header">
      <div className="brand"><div className="brand-mark"><Type className="size-5" strokeWidth={1.8} /></div><span>Dafont Browser</span></div>
      <nav className="main-nav" aria-label="Main navigation">
        <button className={cn('nav-tab', tab === 'browse' && 'active')} onClick={() => setTab('browse')}><Globe2 className="size-4" />Browse</button>
        <button className={cn('nav-tab', tab === 'downloads' && 'active')} onClick={() => setTab('downloads')}><ArrowDownToLine className="size-4" />Downloads{readyCount > 0 && <span className="count">{readyCount}</span>}</button>
      </nav>
      <div className="header-end"><button className="account-scope" title="Ad blocker settings" onClick={() => setSettingsOpen(true)}><ShieldCheck className="size-3.5" />{blockedRequests > 0 ? blockedRequests : ''}</button><Button variant="ghost" size="icon" aria-label="Open settings" title="Settings" onClick={() => setSettingsOpen(true)}><Settings2 /></Button></div>
    </header>

    {notice && <div role="alert" className="notice"><CircleAlert className="size-4 shrink-0" /><span>{notice}</span><Button variant="ghost" size="icon-sm" aria-label="Dismiss message" onClick={() => setNotice('')}><X /></Button></div>}

    <div className="workspace">
      <main className="main-area">
        <div className={cn('catalogue-surface', tab !== 'browse' && 'surface-hidden')}><Catalogue desktop={desktop} packs={data.packs} smoothScrolling={data.settings.smoothScrolling} active={tab === 'browse' && !settingsOpen} fallbackUrl={fallbackUrl} onFallback={setFallbackUrl} onCollect={collect} /></div>

        {tab === 'downloads' && <section className="downloads-surface">
          <div className="page-heading"><div><h1>Downloads</h1><p>Your downloads appear here.</p></div><Button variant="outline" size="sm" onClick={() => setTab('browse')}><Plus />Find more fonts</Button></div>
          {data.packs.length === 0 ? <div className="empty-downloads"><FolderArchive className="size-9" strokeWidth={1.4} /><h2>No font packs yet</h2><p>Add fonts while browsing DaFont, then download your selection here.</p><Button variant="outline" onClick={() => setTab('browse')}>Browse fonts<ArrowRight /></Button></div> : <div className="download-table-wrap"><table className="download-table"><thead><tr><th className="w-10"><Checkbox aria-label="Select all packs" checked={allSelected ? true : selected.size ? 'indeterminate' : false} onCheckedChange={() => setSelected(allSelected ? new Set() : new Set(data.packs.map(p => p.id)))} /></th><th>Font pack</th><th>Status</th><th>Size</th><th><span className="sr-only">Actions</span></th></tr></thead><tbody>{data.packs.map(p => <tr key={p.id}><td><Checkbox aria-label={`Select ${p.name}`} checked={selected.has(p.id)} onCheckedChange={() => toggle(p.id)} /></td><td><button className="font-name" onClick={() => browse('navigate', p.pageUrl)}>{p.name}<ArrowUpRight className="size-3" /></button><div className="table-meta">{p.fontCount ? `${p.fontCount} font file${p.fontCount === 1 ? '' : 's'}` : 'ZIP pack'}{p.license && ` · ${p.license}`}</div>{p.error && <p className={cn('pack-message', p.status === 'error' && 'text-destructive')}>{p.error}</p>}</td><td><Status pack={p} /><PackProgress pack={p} /></td><td className="tabular-nums text-muted-foreground">{bytes(p.bytes)}</td><td><Button variant="ghost" size="sm" disabled={busy || !desktop || p.status === 'installed'} onClick={() => run(p.sha256 ? 'install' : 'download', [p.id])}>{p.sha256 ? <HardDriveDownload /> : <Download />}{p.status === 'installed' ? 'Installed' : p.sha256 ? 'Install' : 'Download'}</Button></td></tr>)}</tbody></table></div>}
        </section>}
      </main>

      <aside className="collection" aria-label="Font collection">
        <div className="collection-heading"><div className="flex items-center gap-2"><ShoppingBag className="size-4 text-muted-foreground" /><h2>Your collection</h2></div><span className="count">{data.packs.length}</span></div>
        {data.packs.length > 0 && <div className="selection-toolbar"><label className="flex items-center gap-2"><Checkbox checked={allSelected ? true : selected.size ? 'indeterminate' : false} onCheckedChange={() => setSelected(allSelected ? new Set() : new Set(data.packs.map(p => p.id)))} />{selected.size} selected</label><Button variant="ghost" size="icon-sm" aria-label="Remove selected packs from collection" title="Remove selected from collection; cached ZIPs are kept" disabled={!selected.size || busy} onClick={() => mutate({ type: 'remove', ids: [...selected] })}><Trash2 className="size-3.5" /></Button></div>}
        <div className="collection-list">
          {data.packs.length === 0 ? <div className="empty-cart"><div className="empty-cart-symbol" aria-hidden="true"><Type className="size-8" strokeWidth={1.25} /><span><Plus className="size-3" /></span></div><p>Added fonts appear here.</p></div> : data.packs.map(p => <div className={cn('collection-item', selected.has(p.id) && 'item-selected')} key={p.id}>
            <Checkbox className="mt-1" aria-label={`Select ${p.name} in collection`} checked={selected.has(p.id)} onCheckedChange={() => toggle(p.id)} />
            <div className="min-w-0 flex-1"><button className="font-name" title={p.name} onClick={() => browse('navigate', p.pageUrl)}>{p.name}</button><div className="font-license">{p.license || 'See licence in font pack'}</div><div className="item-status"><Status pack={p} />{p.bytes > 0 && <span className="tabular-nums">{bytes(p.bytes)}</span>}</div><PackProgress pack={p} />{p.error && <p className={cn('pack-message', p.status === 'error' && 'text-destructive')}>{p.error}</p>}<div className="item-actions">{p.sha256 && p.status !== 'installed' && <button disabled={busy} onClick={() => run('install', [p.id])}>Install pack<ArrowRight className="size-3" /></button>}{p.status === 'error' && <button disabled={busy} onClick={() => run('download', [p.id])}>Retry download<RefreshCw className="size-3" /></button>}</div></div>
            <button className="remove-pack" aria-label={`Remove ${p.name} from collection`} title="Remove from collection; keep cached ZIP" disabled={busy} onClick={() => mutate({ type: 'remove', ids: [p.id] })}><X className="size-3.5" /></button>
          </div>)}
        </div>
        <div className="collection-bottom"><BatchProgress data={data} /><div className="collection-summary"><span>{selected.size} selected</span><span>{readyCount} downloaded</span></div><Button className="w-full" disabled={!toDownload.length || busy || !desktop} onClick={() => run('download', toDownload)}>{busy && data.packs.some(p => p.status === 'downloading') ? <Loader2 className="animate-spin" /> : <Download />}Download{toDownload.length > 0 && <span className="button-count">{toDownload.length}</span>}</Button><Button className="w-full" variant="outline" disabled={!toInstall.length || busy || !desktop} onClick={() => run('install', toInstall)}>{busy && data.packs.some(p => p.status === 'installing') ? <Loader2 className="animate-spin" /> : <HardDriveDownload />}Install selected{toInstall.length > 0 && <span className="button-count">{toInstall.length}</span>}</Button></div>
      </aside>
    </div>

    <Dialog open={settingsOpen} onOpenChange={open => { setSettingsOpen(open); if (!open) setConfirmClear(false); }}><DialogContent aria-describedby={undefined}><DialogTitle className="text-lg font-semibold">Settings</DialogTitle>
      <section className="settings-section"><h3>Appearance</h3><div className="theme-options">{([{ value: 'light', label: 'Light', Icon: Sun }, { value: 'dark', label: 'Dark', Icon: Moon }, { value: 'system', label: 'System', Icon: Monitor }] as const).map(({ value, label, Icon }) => <Button key={value} variant={data.settings.theme === value ? 'default' : 'outline'} className="flex-1" disabled={busy || !desktop} onClick={() => updateSettings({ theme: value })}><Icon />{label}</Button>)}</div></section>
      <section className="settings-section"><div className="setting-row"><label htmlFor="smooth-scrolling">Smooth scrolling</label><Switch id="smooth-scrolling" checked={data.settings.smoothScrolling} disabled={busy || !desktop} onCheckedChange={smoothScrolling => updateSettings({ smoothScrolling })} /></div></section><section className="settings-section"><div className="setting-row adblock-setting"><div><label htmlFor="adblock">Block ads and trackers</label></div><Switch id="adblock" checked={data.settings.adblockEnabled} disabled={busy || !desktop} onCheckedChange={adblockEnabled => updateSettings({ adblockEnabled })} /></div></section><section className="settings-section"><h3>Downloaded ZIPs</h3><div className="setting-row"><label htmlFor="retention">Automatically clear after</label><select id="retention" disabled={busy || !desktop} value={data.settings.retentionDays} onChange={e => updateSettings({ retentionDays: Number(e.target.value) })}><option value={3}>3 days</option><option value={7}>7 days</option><option value={14}>14 days</option><option value={30}>30 days</option><option value={0}>Never</option></select></div><div className="cache-row"><span><FolderArchive className="size-4" />{bytes(cacheBytes)} cached across {data.cachePacks} pack{data.cachePacks === 1 ? '' : 's'}</span><Button variant="outline" size="sm" disabled={busy || !desktop} onClick={() => setConfirmClear(true)}><Trash2 />Clear cache</Button></div>{confirmClear && <div className="cache-confirm" role="alert"><p>Delete all cached ZIPs? Your installed fonts will stay installed.</p><div className="flex gap-2 mt-3"><Button variant="destructive" size="sm" onClick={async () => { await mutate({ type: 'clearCache' }); setConfirmClear(false); }}>Clear downloaded ZIPs</Button><Button variant="ghost" size="sm" onClick={() => setConfirmClear(false)}>Cancel</Button></div></div>}</section>
      <details className="settings-help"><summary>Help</summary><div><p>Preview text and size apply to the catalogue. Previews are images supplied by DaFont; font packs download when you choose Download.</p><p>Install selected installs downloaded fonts for your Windows account. Font files are validated, existing fonts are kept, and unsuccessful pack installations are rolled back.</p><p>ZIP retention is checked on opening and hourly while running. Clearing cached ZIPs leaves installed fonts in place.</p><p>Smooth scrolling softens mouse-wheel movement. Precision touchpads retain native scrolling. Reduced-motion settings take priority.</p><p>The catalogue loads listings and previews without site ads. The ad blocker applies when the original DaFont site is open. {blockedRequests} requests blocked this session.</p></div></details><section className="settings-section settings-about"><PackageCheck className="size-4" /><div><strong>Dafont Browser <span>0.2.0</span></strong><p>Built from DFIS by egoistpizza. Font licences remain with their authors.</p></div></section>
    </DialogContent></Dialog>
  </div>;
}

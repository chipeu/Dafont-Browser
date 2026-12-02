import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ArrowDownToLine, ArrowLeft, ArrowRight, ArrowUpRight, Check, CheckCheck, ChevronRight, CircleAlert, Download, FolderArchive, Globe2, HardDriveDownload, Loader2, Monitor, Moon, PackageCheck, Plus, RefreshCw, Search, Settings2, ShieldCheck, ShoppingBag, Sun, Trash2, Type, X } from 'lucide-react';
import { Button } from './components/ui/button';
import { Checkbox } from './components/ui/checkbox';
import { Dialog, DialogContent, DialogDescription, DialogTitle } from './components/ui/dialog';
import { Switch } from './components/ui/switch';
import { PackProgress, BatchProgress } from './components/pack-progress';
import { cn } from './lib/utils';
import type { Pack, Settings, Snapshot } from './types';

const initial: Snapshot = { packs: [], settings: { theme: 'system', retentionDays: 7, adblockEnabled: true }, cacheBytes: 0, cachePacks: 0, operation: null };
function bytes(n: number) { return n >= 1048576 ? `${(n / 1048576).toFixed(1)} MB` : n > 0 ? `${Math.ceil(n / 1024)} KB` : '—'; }
const labels: Record<Pack['status'], string> = { queued: 'In cart', downloading: 'Downloading', downloaded: 'Ready to install', installing: 'Installing', installed: 'Installed', error: 'Needs attention' };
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
  const [search, setSearch] = useState('');
  const [url, setUrl] = useState('https://www.dafont.com/');
  const [loading, setLoading] = useState(true);
  const [browserError, setBrowserError] = useState('');
  const [browserReady, setBrowserReady] = useState(false);
  const viewport = useRef<HTMLDivElement>(null);
  const initialized = useRef(false);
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
    if (!desktop) { setLoading(false); return; }
    let disposed = false;
    const unlisteners: (() => void)[] = [];
    const register = async () => {
      const stateOff = await listen<Snapshot>('state-changed', e => accept(e.payload));
      const navOff = await listen<{ url: string; loading: boolean }>('browser-navigation', e => { setUrl(e.payload.url); setLoading(e.payload.loading); });
      const errorOff = await listen<string>('browser-error', e => setNotice(e.payload));
      const blockOff = await listen<number>('adblock-count', e => setBlockedRequests(e.payload));
      if (disposed) { stateOff(); navOff(); errorOff(); blockOff(); return; }
      unlisteners.push(stateOff, navOff, errorOff, blockOff);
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

  useEffect(() => {
    if (!desktop || !viewport.current || initialized.current) return;
    initialized.current = true;
    const rect = viewport.current.getBoundingClientRect();
    invoke('browser_init', { bounds: { x: rect.x, y: rect.y, width: rect.width, height: rect.height } }).then(() => { setBrowserReady(true); invoke('browser_action', { action: 'theme' }).catch(() => {}); }).catch(e => { setBrowserError(String(e)); initialized.current = false; });
  }, [desktop]);

  useEffect(() => {
    if (!desktop || !browserReady || !viewport.current) return;
    const update = () => {
      const rect = viewport.current!.getBoundingClientRect();
      invoke('browser_action', { action: 'layout', visible: tab === 'browse' && !settingsOpen, bounds: { x: rect.x, y: rect.y, width: rect.width, height: rect.height } }).catch(e => setBrowserError(String(e)));
    };
    update();
    const observer = new ResizeObserver(update); observer.observe(viewport.current);
    return () => observer.disconnect();
  }, [browserReady, desktop, settingsOpen, tab]);

  const mutate = async (change: object) => {
    try { accept(await invoke<Snapshot>('change', { change })); } catch (e) { setNotice(String(e)); }
  };
  const run = async (action: 'download' | 'install', ids: string[]) => {
    if (!ids.length || busy) return;
    setBusy(true); setNotice('');
    try { await invoke('run_batch', { action, ids }); } catch (e) { setNotice(String(e)); }
    finally { setBusy(false); }
  };
  const browse = (action: string, destination?: string) => {
    setTab('browse'); setBrowserError('');
    if (action === 'navigate' || action === 'reload') setLoading(true);
    invoke('browser_action', { action, url: destination }).catch(e => { setLoading(false); setBrowserError(String(e)); });
  };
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
      <div className="header-end"><button className="account-scope" title="Ad blocker settings" onClick={() => setSettingsOpen(true)}><ShieldCheck className="size-3.5" />{data.settings.adblockEnabled ? `Ad blocker on · ${blockedRequests} blocked` : 'Ad blocker off'}</button><Button variant="ghost" size="icon" aria-label="Open settings" title="Settings" onClick={() => setSettingsOpen(true)}><Settings2 /></Button></div>
    </header>

    {notice && <div role="alert" className="notice"><CircleAlert className="size-4 shrink-0" /><span>{notice}</span><Button variant="ghost" size="icon-sm" aria-label="Dismiss message" onClick={() => setNotice('')}><X /></Button></div>}

    <div className="workspace">
      <main className="main-area">
        <div className={cn('browse-surface', tab !== 'browse' && 'surface-hidden')}>
          <div className="browser-toolbar">
            <div className="browser-history"><Button variant="ghost" size="icon-sm" aria-label="Back" onClick={() => browse('back')} disabled={!desktop}><ArrowLeft /></Button><Button variant="ghost" size="icon-sm" aria-label="Forward" onClick={() => browse('forward')} disabled={!desktop}><ArrowRight /></Button><Button variant="ghost" size="icon-sm" aria-label="Reload DaFont" onClick={() => browse('reload')} disabled={!desktop}><RefreshCw className={cn(loading && 'animate-spin')} /></Button></div>
            <form className="search-field" onSubmit={e => { e.preventDefault(); browse('navigate', `https://www.dafont.com/search.php?q=${encodeURIComponent(search)}`); }}><Search className="size-3.5" /><input aria-label="Search DaFont" placeholder="Search DaFont" value={search} onChange={e => setSearch(e.target.value)} disabled={!desktop} /><kbd>Enter</kbd></form>
            <Button variant="ghost" size="sm" onClick={() => browse('navigate', 'https://www.dafont.com/')} disabled={!desktop}>dafont.com<ArrowUpRight className="size-3" /></Button>
          </div>
          <div className="site-location"><span className="flex items-center gap-1.5"><Globe2 className="size-3" /><span className="truncate">{url.replace('https://www.', '').replace('https://', '')}</span></span><span className="shrink-0">Choose fonts. Add to cart.</span></div>
          <div className="browser-viewport" ref={viewport}>
            <div className="browser-placeholder">
              {browserError ? <><CircleAlert className="size-8 text-muted-foreground" /><h2>DaFont couldn’t open</h2><p>{browserError}</p><Button onClick={() => browse('reload')} variant="outline"><RefreshCw />Try again</Button></> : desktop ? <><Globe2 className="size-8 text-muted-foreground" /><h2>Opening DaFont</h2><p>Your font collection starts here.</p></> : <><Globe2 className="size-8 text-muted-foreground" /><h2>Browse in the desktop app</h2><p>The Windows app opens the real DaFont website here, with an Add to cart button beside each font.</p><span className="preview-note">Web preview · Desktop features are unavailable</span></>}
            </div>
          </div>
          <div className="browser-footer"><span className="flex items-center gap-1.5"><span className={cn('connection-dot', loading && 'loading-dot')} />{loading ? 'Loading DaFont…' : 'DaFont website'}</span><span>ZIP packs stay in your app cache</span></div>
        </div>

        {tab === 'downloads' && <section className="downloads-surface">
          <div className="page-heading"><div><h1>Downloads</h1><p>Your font packs, ready when you are.</p></div><Button variant="outline" size="sm" onClick={() => setTab('browse')}><Plus />Find more fonts</Button></div>
          {data.packs.length === 0 ? <div className="empty-downloads"><FolderArchive className="size-9" strokeWidth={1.4} /><h2>No font packs yet</h2><p>Add fonts while browsing DaFont, then download your selection here.</p><Button variant="outline" onClick={() => setTab('browse')}>Browse fonts<ArrowRight /></Button></div> : <div className="download-table-wrap"><table className="download-table"><thead><tr><th className="w-10"><Checkbox aria-label="Select all packs" checked={allSelected ? true : selected.size ? 'indeterminate' : false} onCheckedChange={() => setSelected(allSelected ? new Set() : new Set(data.packs.map(p => p.id)))} /></th><th>Font pack</th><th>Status</th><th>Size</th><th><span className="sr-only">Actions</span></th></tr></thead><tbody>{data.packs.map(p => <tr key={p.id}><td><Checkbox aria-label={`Select ${p.name}`} checked={selected.has(p.id)} onCheckedChange={() => toggle(p.id)} /></td><td><button className="font-name" onClick={() => browse('navigate', p.pageUrl)}>{p.name}<ArrowUpRight className="size-3" /></button><div className="table-meta">{p.fontCount ? `${p.fontCount} font file${p.fontCount === 1 ? '' : 's'}` : 'ZIP pack'}{p.license && ` · ${p.license}`}</div>{p.error && <p className={cn('pack-message', p.status === 'error' && 'text-destructive')}>{p.error}</p>}</td><td><Status pack={p} /><PackProgress pack={p} /></td><td className="tabular-nums text-muted-foreground">{bytes(p.bytes)}</td><td><Button variant="ghost" size="sm" disabled={busy || !desktop || p.status === 'installed'} onClick={() => run(p.sha256 ? 'install' : 'download', [p.id])}>{p.sha256 ? <HardDriveDownload /> : <Download />}{p.status === 'installed' ? 'Installed' : p.sha256 ? 'Install' : 'Download'}</Button></td></tr>)}</tbody></table></div>}
          <div className="download-explainer"><ShieldCheck className="size-4" /><p>Font files are checked before installation. Existing fonts are kept.</p></div>
        </section>}
      </main>

      <aside className="collection" aria-label="Font cart">
        <div className="collection-heading"><div className="flex items-center gap-2"><ShoppingBag className="size-4 text-muted-foreground" /><h2>Your collection</h2></div><span className="count">{data.packs.length}</span></div>
        <p className="collection-description">Collect a few. Install when you’re ready.</p>
        {data.packs.length > 0 && <div className="selection-toolbar"><label className="flex items-center gap-2"><Checkbox checked={allSelected ? true : selected.size ? 'indeterminate' : false} onCheckedChange={() => setSelected(allSelected ? new Set() : new Set(data.packs.map(p => p.id)))} />{selected.size} selected</label><Button variant="ghost" size="icon-sm" aria-label="Remove selected packs from cart" title="Remove selected from cart; cached ZIPs are kept" disabled={!selected.size || busy} onClick={() => mutate({ type: 'remove', ids: [...selected] })}><Trash2 className="size-3.5" /></Button></div>}
        <div className="collection-list">
          {data.packs.length === 0 ? <div className="empty-cart"><div className="empty-cart-symbol"><Type className="size-8" strokeWidth={1.25} /><span><Plus className="size-3" /></span></div><h3>A good font is worth keeping.</h3><p>Click <strong>Add to cart</strong> beside any font on DaFont. Your picks will appear here.</p><div className="empty-cart-steps"><span>Browse</span><ChevronRight /><span>Download</span><ChevronRight /><span>Install</span></div></div> : data.packs.map(p => <div className={cn('collection-item', selected.has(p.id) && 'item-selected')} key={p.id}>
            <Checkbox className="mt-1" aria-label={`Select ${p.name} in cart`} checked={selected.has(p.id)} onCheckedChange={() => toggle(p.id)} />
            <div className="min-w-0 flex-1"><button className="font-name" title={p.name} onClick={() => browse('navigate', p.pageUrl)}>{p.name}</button><div className="font-license">{p.license || 'See licence in font pack'}</div><div className="item-status"><Status pack={p} />{p.bytes > 0 && <span className="tabular-nums">{bytes(p.bytes)}</span>}</div><PackProgress pack={p} />{p.error && <p className={cn('pack-message', p.status === 'error' && 'text-destructive')}>{p.error}</p>}<div className="item-actions">{p.sha256 && p.status !== 'installed' && <button disabled={busy} onClick={() => run('install', [p.id])}>Install pack<ArrowRight className="size-3" /></button>}{p.status === 'error' && <button disabled={busy} onClick={() => run('download', [p.id])}>Retry download<RefreshCw className="size-3" /></button>}</div></div>
            <button className="remove-pack" aria-label={`Remove ${p.name} from cart`} title="Remove from cart; keep cached ZIP" disabled={busy} onClick={() => mutate({ type: 'remove', ids: [p.id] })}><X className="size-3.5" /></button>
          </div>)}
        </div>
        <div className="collection-bottom"><BatchProgress data={data} /><div className="collection-summary"><span>{selected.size} selected</span><span>{readyCount} downloaded</span></div><Button className="w-full" disabled={!toDownload.length || busy || !desktop} onClick={() => run('download', toDownload)}>{busy && data.packs.some(p => p.status === 'downloading') ? <Loader2 className="animate-spin" /> : <Download />}Download{toDownload.length > 0 && <span className="button-count">{toDownload.length}</span>}</Button><Button className="w-full" variant="outline" disabled={!toInstall.length || busy || !desktop} onClick={() => run('install', toInstall)}>{busy && data.packs.some(p => p.status === 'installing') ? <Loader2 className="animate-spin" /> : <HardDriveDownload />}Install selected{toInstall.length > 0 && <span className="button-count">{toInstall.length}</span>}</Button><p className="collection-footnote">Downloading won’t install any fonts.</p></div>
      </aside>
    </div>

    <Dialog open={settingsOpen} onOpenChange={open => { setSettingsOpen(open); if (!open) setConfirmClear(false); }}><DialogContent><DialogTitle className="text-lg font-semibold">Settings</DialogTitle><DialogDescription className="mt-1 text-sm text-muted-foreground">Make Dafont Browser feel at home.</DialogDescription>
      <section className="settings-section"><h3>Appearance</h3><p>Applies to the app and the DaFont website.</p><div className="theme-options">{([{ value: 'light', label: 'Light', Icon: Sun }, { value: 'dark', label: 'Dark', Icon: Moon }, { value: 'system', label: 'System', Icon: Monitor }] as const).map(({ value, label, Icon }) => <Button key={value} variant={data.settings.theme === value ? 'default' : 'outline'} className="flex-1" disabled={busy || !desktop} onClick={() => updateSettings({ theme: value })}><Icon />{label}</Button>)}</div></section>
      <section className="settings-section"><div className="setting-row adblock-setting"><div><label htmlFor="adblock">Block ads and trackers</label><p>Block known ad networks and hide ad spaces on DaFont.</p></div><Switch id="adblock" checked={data.settings.adblockEnabled} disabled={busy || !desktop} onCheckedChange={adblockEnabled => updateSettings({ adblockEnabled })} /></div><p className="setting-note">{blockedRequests} requests blocked this session. Changing this setting reloads DaFont.</p></section><section className="settings-section"><h3>Downloaded ZIPs</h3><p>Keep font packs here to install again later.</p><div className="setting-row"><label htmlFor="retention">Automatically clear after</label><select id="retention" disabled={busy || !desktop} value={data.settings.retentionDays} onChange={e => updateSettings({ retentionDays: Number(e.target.value) })}><option value={3}>3 days</option><option value={7}>7 days</option><option value={14}>14 days</option><option value={30}>30 days</option><option value={0}>Never</option></select></div><div className="cache-row"><span><FolderArchive className="size-4" />{bytes(cacheBytes)} cached across {data.cachePacks} pack{data.cachePacks === 1 ? '' : 's'}</span><Button variant="outline" size="sm" disabled={busy || !desktop} onClick={() => setConfirmClear(true)}><Trash2 />Clear cache</Button></div>{confirmClear && <div className="cache-confirm" role="alert"><p>Delete all cached ZIPs? Your installed fonts will stay installed.</p><div className="flex gap-2 mt-3"><Button variant="destructive" size="sm" onClick={async () => { await mutate({ type: 'clearCache' }); setConfirmClear(false); }}>Clear downloaded ZIPs</Button><Button variant="ghost" size="sm" onClick={() => setConfirmClear(false)}>Cancel</Button></div></div>}<p className="setting-note">Expired ZIPs are cleared on opening, hourly while running, or when retention changes. Installed fonts stay installed.</p></section>
      <section className="settings-section settings-about"><PackageCheck className="size-4" /><div><strong>Dafont Browser <span>0.1.0</span></strong><p>Built from DFIS by egoistpizza. Font licences remain with their authors.</p></div></section>
    </DialogContent></Dialog>
  </div>;
}

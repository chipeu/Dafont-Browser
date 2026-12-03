import { familyKey, PreferenceButtons } from '../lib/font-library';
import type { FontPreference } from '../types';
import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { ArrowLeft, ArrowRight, ArrowUpRight, Check, ChevronRight, CircleAlert, Clock3, Globe2, Loader2, Plus, RefreshCw, Search, TrendingUp, Type, X } from 'lucide-react';
import { Button } from './ui/button';
import { cn } from '../lib/utils';
import { requestPreview, previewFallbacks } from '../lib/preview-pool';
import { useInertiaScroll } from '../hooks/use-inertia-scroll';
import type { Pack } from '../types';

export type CatalogFont = { id: string; name: string; author: string; license: string; category: string; pageUrl: string; previewUrl: string | null };
type CategoryGroup = { name: string; categories: { id: number; name: string }[] };
type Request = { mode: 'new' | 'top' | 'search' | 'category'; category: number | null; query: string; page: number; sort: 'date' | 'pop' };
type Page = { fonts: CatalogFont[]; page: number; hasNext: boolean; sourceUrl: string; cached: boolean };
const initial: Request = { mode: 'new', category: null, query: '', page: 1, sort: 'date' };
const defaultSample = 'The quick brown fox';

function useDebounced<T>(value: T, delay: number) {
  const [result, setResult] = useState(value);
  useEffect(() => { const timer = setTimeout(() => setResult(value), delay); return () => clearTimeout(timer); }, [value, delay]);
  return result;
}

export function previewUrl(font: CatalogFont, sample: string) {
  if (!font.previewUrl) return null;
  const url = new URL(font.previewUrl);
  if (url.pathname === '/preview.php') {
    url.searchParams.set('text', (sample.trim() || font.name).slice(0, 80));
  }
  return url.toString();
}

export function FontPreview({ font, sample, size, active = true, onOpen }: { font: CatalogFont; sample: string; size: number; active?: boolean; onOpen?: () => void }) {
  const element = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);
  const [source, setSource] = useState<{ data: string; url: string; text: string; original: boolean } | null>(null);
  const [error, setError] = useState(false); const [pending, setPending] = useState(false); const [retry, setRetry] = useState(0);
  const [dimensions, setDimensions] = useState({ width: 0, height: 0 });
  const url = previewUrl(font, sample);
  const template = source?.url ? new URL(source.url) : font.previewUrl ? new URL(font.previewUrl) : null;
  const baseSize = Number(template?.searchParams.get('size')) || 65;
  const scale = size / (baseSize * (template?.searchParams.get('psize') === 'l' ? 2 : 1));
  useEffect(() => {
    const observer = new IntersectionObserver(entries => setVisible(entries[0].isIntersecting), { rootMargin: '180px' });
    if (element.current) observer.observe(element.current);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    if (!active || !visible) return;
    const controller = new AbortController(); const signal = controller.signal;
    setError(false); setPending(true);
    const attempted = new Set<string>();
    const tryImage = async (candidate: string, original: boolean) => {
      if (signal.aborted || attempted.has(candidate)) return false;
      attempted.add(candidate);
      try {
        const data = await requestPreview(candidate, signal);
        if (signal.aborted) return false;
        setSource({ data, url: candidate, text: original ? font.name : sample.trim() || font.name, original });
        return true;
      } catch { return false; }
    };
    const load = async () => {
      try {
        if (url && await tryImage(url, new URL(url).pathname !== '/preview.php')) return;
        if (font.previewUrl && await tryImage(font.previewUrl, true)) return;
        // Recover a fresh template from the font's own page, then its original specimen.
        let candidates: string[] = [];
        try { candidates = await previewFallbacks(font.pageUrl, signal); } catch { /* Original template can still work offline. */ }
        for (const candidate of candidates) {
          if (signal.aborted) return;
          const custom = previewUrl({ ...font, previewUrl: candidate }, sample);
          if (custom && await tryImage(custom, new URL(candidate).pathname !== '/preview.php')) return;
          if (await tryImage(candidate, true)) return;
        }
        if (!signal.aborted) setError(true);
      } finally { if (!signal.aborted) setPending(false); }
    };
    void load(); return () => controller.abort();
  }, [url, font.previewUrl, font.pageUrl, font.name, sample, visible, retry, active]);
  return <div className="preview-block"><div ref={element} className="font-preview-viewport" style={{ height: Math.max(90, size * 1.5 + 18, dimensions.height * scale + 12) }} aria-busy={pending}>
    {source && <img className={cn('font-preview-image', pending && 'preview-updating')} src={source.data} alt={`${font.name} ${source.original ? 'original preview' : `preview: ${source.text}`}`} draggable={false} style={{ width: dimensions.width ? dimensions.width * scale : undefined, height: dimensions.height ? dimensions.height * scale : size }} onLoad={event => setDimensions({ width: event.currentTarget.naturalWidth, height: event.currentTarget.naturalHeight })} />}
    {!source && !error && <div className="preview-placeholder" aria-label="Loading preview"><span /><span /><span /></div>}
    {!source && error && <div className="preview-error">Preview unavailable<button onClick={() => setRetry(n => n + 1)}>Retry</button>{onOpen && <button onClick={onOpen}>View on DaFont</button>}</div>}
  </div>{source && !pending && (source.original || error) && <div className="preview-fallback-note"><span>{error ? 'Previous preview' : 'Original preview'}</span>{error && <button onClick={() => setRetry(n => n + 1)}>Retry</button>}</div>}</div>;
}

function WebsiteFallback({ url, active, onClose }: { url: string; active: boolean; onClose: () => void }) {
  const viewport = useRef<HTMLDivElement>(null); const [error, setError] = useState(''); const [ready, setReady] = useState(false);
  useEffect(() => {
    let disposed = false;
    const rect = viewport.current!.getBoundingClientRect();
    invoke('browser_init', { bounds: { x: rect.x, y: rect.y, width: rect.width, height: rect.height } }).then(async () => {
      if (disposed) { await invoke('browser_action', { action: 'close' }).catch(() => {}); return; }
      await invoke('browser_action', { action: 'navigate', url });
      setReady(true);
    }).catch(e => { if (!disposed) setError(String(e)); });
    return () => { disposed = true; invoke('browser_action', { action: 'close' }).catch(() => {}); };
  }, []);
  useEffect(() => {
    if (!ready) return;
    invoke('browser_action', { action: 'navigate', url }).catch(e => setError(String(e)));
  }, [url, ready]);
  useEffect(() => {
    if (!ready) return;
    const layout = () => { const r = viewport.current!.getBoundingClientRect(); invoke('browser_action', { action: 'layout', visible: active, bounds: { x: r.x, y: r.y, width: r.width, height: r.height } }).catch(e => setError(String(e))); };
    layout(); const observer = new ResizeObserver(layout); observer.observe(viewport.current!); return () => observer.disconnect();
  }, [ready, active]);
  return <section className="website-fallback"><div className="fallback-toolbar"><Button variant="outline" size="sm" onClick={onClose}><ArrowLeft />Back to catalogue</Button><span>dafont.com</span><Button variant="ghost" size="icon-sm" aria-label="Reload DaFont" onClick={() => invoke('browser_action', { action: 'reload' }).catch(e => setError(String(e)))}><RefreshCw /></Button></div><div className="fallback-viewport" ref={viewport}>{error ? <div className="catalogue-empty"><CircleAlert /><h2>DaFont couldn’t open</h2><p>{error}</p></div> : <div className="catalogue-empty"><Loader2 className="animate-spin" /><p>Opening DaFont…</p></div>}</div></section>;
}

export function Catalogue({ desktop, packs, smoothScrolling, active, fallbackUrl, onFallback, onCollect, preferences = {}, onPreference }: { desktop: boolean; preferences?: Record<string, FontPreference>; onPreference?: (family: string, patch: Partial<FontPreference>) => Promise<void>; packs: Pack[]; smoothScrolling: boolean; active: boolean; fallbackUrl: string | null; onFallback: (url: string | null) => void; onCollect: (font: CatalogFont) => Promise<void> }) {
  const [request, setRequest] = useState(initial); const [query, setQuery] = useState('');
  const [sample, setSample] = useState(defaultSample); const [size, setSize] = useState(48);
  const previewSample = useDebounced(sample, 350);
  const [groups, setGroups] = useState<CategoryGroup[]>([]); const [categoryError, setCategoryError] = useState('');
  const [result, setResult] = useState<Page | null>(null); const [error, setError] = useState('');
  const [loading, setLoading] = useState(desktop); const [refresh, setRefresh] = useState(0);
  const [adding, setAdding] = useState(new Set<string>()); const [collectError, setCollectError] = useState('');
  const list = useRef<HTMLDivElement>(null); const sequence = useRef(0); const usedRefresh = useRef(0);
  const [expanded, setExpanded] = useState(new Set(['Basic']));
  useInertiaScroll(list, smoothScrolling && !loading && active && !fallbackUrl);
  useEffect(() => {
    if (!desktop) return;
    let cancelled = false;
    invoke<CategoryGroup[]>('catalog_categories').then(data => { if (!cancelled) { setGroups(data); setCategoryError(''); } }, e => { if (!cancelled) setCategoryError(String(e)); });
    return () => { cancelled = true; };
  }, [desktop, refresh]);
  useEffect(() => {
    if (!desktop) return;
    const current = ++sequence.current; setLoading(true); setError('');
    invoke<Page>('catalog_page', { request, refresh: (() => { const forced = refresh !== usedRefresh.current; usedRefresh.current = refresh; return forced; })() }).then(data => { if (current === sequence.current) { setResult(data); setLoading(false); list.current?.scrollTo(0, 0); } }, e => { if (current === sequence.current) { setError(String(e)); setLoading(false); } });
    return () => { sequence.current++; };
  }, [desktop, request, refresh]);
  const choose = (mode: Request['mode'], category: number | null = null) => { setQuery(''); setRequest({ ...initial, mode, category, sort: mode === 'top' ? 'pop' : 'date' }); onFallback(null); };
  const categoryName = groups.flatMap(g => g.categories).find(c => c.id === request.category)?.name;
  const title = request.mode === 'search' ? `Results for “${request.query}”` : request.mode === 'category' ? categoryName || 'Category' : request.mode === 'top' ? 'Popular fonts' : 'New fonts';
  const collect = async (font: CatalogFont) => { setCollectError(''); setAdding(previous => new Set(previous).add(font.id)); try { await onCollect(font); } catch (e) { setCollectError(String(e)); } finally { setAdding(previous => { const next = new Set(previous); next.delete(font.id); return next; }); } };
  return <div className="catalogue">
    <aside className="category-sidebar" aria-label="Font categories"><div className="category-shortcuts"><button className={cn('category-link', request.mode === 'new' && 'selected')} onClick={() => choose('new')}><Clock3 />New fonts</button><button className={cn('category-link', request.mode === 'top' && 'selected')} onClick={() => choose('top')}><TrendingUp />Popular fonts</button></div><div className="category-groups">
      {groups.map(group => <details key={group.name} className="category-group" open={expanded.has(group.name)} onToggle={event => { const open = event.currentTarget.open; setExpanded(previous => { if (previous.has(group.name) === open) return previous; const next = new Set(previous); if (open) next.add(group.name); else next.delete(group.name); return next; }); }}><summary><ChevronRight />{group.name}</summary><div>{group.categories.map(category => <button key={category.id} className={cn('category-link subcategory', request.mode === 'category' && request.category === category.id && 'selected')} aria-current={request.category === category.id ? 'page' : undefined} onClick={() => choose('category', category.id)}>{category.name}</button>)}</div></details>)}
      {categoryError && <div className="category-error"><span>Categories unavailable</span><button title={categoryError} onClick={() => setRefresh(n => n + 1)}>Retry</button></div>}
      {loading && !groups.length && <div className="category-skeleton" aria-label="Loading categories"><span /><span /><span /><span /></div>}
    </div><button className="category-site-link" disabled={!desktop} onClick={() => onFallback('https://www.dafont.com/')}><Globe2 />Open DaFont<ArrowUpRight /></button></aside>
    <div className="catalogue-main">
      {fallbackUrl ? <WebsiteFallback url={fallbackUrl} active={active} onClose={() => onFallback(null)} /> : <>
        <div className="catalogue-search"><form className="catalogue-search-field" onSubmit={e => { e.preventDefault(); if (query.trim()) setRequest({ ...initial, mode: 'search', query: query.trim() }); else choose('new'); }}><Search /><input aria-label="Search fonts" placeholder="Search fonts" value={query} maxLength={120} onChange={e => setQuery(e.target.value)} disabled={!desktop} />{query && <button type="button" aria-label="Clear search" onClick={() => { setQuery(''); choose('new'); }}><X /></button>}<Button type="submit" variant="secondary" size="sm" disabled={!desktop}>Search</Button></form></div>
        <div className="preview-controls"><label className="sample-field"><Type /><input aria-label="Preview text" placeholder="Type preview text" value={sample} maxLength={80} onChange={e => setSample(e.target.value)} /></label><div className="preview-size"><label htmlFor="preview-size">Size</label><input id="preview-size" aria-label="Preview size" type="range" min={24} max={96} step={1} value={size} onChange={e => setSize(Number(e.target.value))} /><output htmlFor="preview-size">{size}px</output></div></div>
        <div className="catalogue-heading"><h1>{title}</h1><div><select aria-label="Sort fonts" value={request.sort} onChange={e => setRequest(previous => ({ ...previous, sort: e.target.value as Request['sort'], page: 1 }))} disabled={!desktop}><option value="date">Recently added</option><option value="pop">Most downloaded</option></select><Button variant="ghost" size="icon-sm" aria-label="Refresh catalogue" disabled={!desktop || loading} onClick={() => setRefresh(n => n + 1)}><RefreshCw className={cn(loading && 'animate-spin')} /></Button></div></div>
        {(collectError || result?.cached) && <div className="catalogue-message" role="status">{collectError || 'Showing cached results. DaFont is currently unavailable.'}</div>}
        <div ref={list} className="font-results" tabIndex={0} aria-label="Font results" aria-busy={loading}>
          {!desktop ? <div className="catalogue-empty"><Globe2 /><h2>Browse in the desktop app</h2></div> : loading ? <div className="catalogue-loading" role="status" aria-label="Loading fonts">{[0,1,2,3].map(n => <div className="font-row-skeleton" key={n}><span /><div /></div>)}</div> : error ? <div className="catalogue-empty"><CircleAlert /><h2>Couldn’t load fonts</h2><p>{error}</p><div className="flex gap-2"><Button variant="outline" onClick={() => setRefresh(n => n + 1)}><RefreshCw />Try again</Button><Button variant="ghost" onClick={() => onFallback(result?.sourceUrl || 'https://www.dafont.com/')}><ArrowUpRight />Open DaFont</Button></div></div> : !result?.fonts.length ? <div className="catalogue-empty"><Search /><h2>No fonts found</h2><Button variant="outline" onClick={() => choose('new')}>Browse new fonts</Button></div> : <div className="font-result-page" key={`${request.mode}-${request.category}-${request.query}-${request.page}`}>
            {result.fonts.map(font => { const added = packs.some(p => p.id === font.id); return <article className="font-result" key={font.id}><div className="font-result-header"><div className="font-result-info"><button className="font-result-name" onClick={() => onFallback(font.pageUrl)} title="Open font on DaFont">{font.name}<ArrowUpRight /></button>{font.author && <span className="font-author">{font.author}</span>}</div><PreferenceButtons family={font.name} value={preferences[familyKey(font.name)]} onChange={patch => onPreference?.(font.name, { ...patch, catalog: font }).catch(e => setCollectError(String(e)))} /><Button variant={added ? 'secondary' : 'outline'} size="sm" disabled={added || adding.has(font.id)} aria-label={`${added ? 'In collection' : 'Add to collection'}: ${font.name}`} onClick={() => collect(font)}>{adding.has(font.id) ? <Loader2 className="animate-spin" /> : added ? <Check /> : <Plus />}<span>{added ? 'Added' : 'Add to collection'}</span></Button></div><FontPreview font={font} sample={previewSample} size={size} active={active} onOpen={() => onFallback(font.pageUrl)} /><div className="font-result-meta"><span>{font.category}</span><span>{font.license || 'Licence in font pack'}</span></div></article>; })}
            <div className="catalogue-pagination"><Button variant="outline" size="sm" disabled={request.page <= 1} onClick={() => setRequest(previous => ({ ...previous, page: previous.page - 1 }))}><ArrowLeft />Previous</Button><span>Page {request.page}</span><Button variant="outline" size="sm" disabled={!result.hasNext} onClick={() => setRequest(previous => ({ ...previous, page: previous.page + 1 }))}>Next<ArrowRight /></Button></div>
          </div>}
        </div>
      </>}
    </div>
  </div>;
}

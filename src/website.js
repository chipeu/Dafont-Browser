(() => {
  if (window.top !== window || !/^(www\.)?dafont\.com$/.test(location.hostname)) return;
  let theme = 'system';
  let selected = new Set();
  let adblock = true;
  const media = matchMedia('(prefers-color-scheme: dark)');
  const css = `
    .width { min-width: 0 !important; width: 100% !important; }
    #menuthemes, #themes1 { max-width: 100% !important; overflow-x: auto !important; }
    html[data-db-adblock] :is(ins.adsbygoogle, [id^="div-gpt-ad-"], [id^="google_ads"], iframe[id^="google_ads"], #ad2, #sky) { display: none !important; }
    html[data-db-adblock] div[style*="width:728px"][style*="height:90px"], html[data-db-adblock] div[style*="width:120px;height:600px;float:left"] { display: none !important; }
    html[data-db-adblock] div[style*="margin-left:140px;display:block"] { margin-left: 0 !important; }
    .tdn.upper { white-space: normal !important; }
    .db-cart-button { position: relative; z-index: 1; }
    @media (max-width: 850px) {
      .alpha { position: static !important; white-space: normal !important; margin: 10px 0 !important; }
      .menu { margin-bottom: 10px !important; }
      .lv1left, .lv1right { height: auto !important; min-height: 23px !important; }
      .lv1right { overflow-wrap: anywhere; }
    }
    html[data-db-dark] { color-scheme: dark; background: #171717 !important; }
    html[data-db-dark] body { background: #171717 !important; color: #ededed !important; }
    html[data-db-dark] :is(div, td, p, span, label, li, h1, h2, h3) { color: #ededed !important; }
    html[data-db-dark] :is(#main, #body, #content, .content, .lv2right, .dlbox, .comment, .box, #footer) { background-color: #171717 !important; color: #ededed !important; }
    html[data-db-dark] :is(.dfbg, .headindex, .head, .menutitle, .lv1left, .lv1right, .titlebar, .headerpage, h1, .settings, .settingshead, .filename, .select, .contain, td[bgcolor], tr[bgcolor]) { background-color: #292929 !important; color: #ededed !important; border-color: #424242 !important; }
    html[data-db-dark] :is(a, a:visited, .black) { color: #e5e5e5 !important; }
    html[data-db-dark] a:hover { color: #ff9999 !important; }
    html[data-db-dark] :is(.light, .grey, .gray) { color: #b6b6b6 !important; }
    html[data-db-dark] :is(input, select, textarea, button) { background: #262626 !important; color: #f5f5f5 !important; border-color: #777 !important; }
    html[data-db-dark] :is(.preview, .preview_s, .preview_xs, .preview_l, .previewlarge, #preview, .imgfont) { filter: invert(1); background-color: #fff !important; }
    html[data-db-dark] img[src*="/preview/"], html[data-db-dark] img[src*="/img/charmap/"] { filter: invert(1); }
    html[data-db-dark] :is(.preview, .preview_s, .preview_xs, .preview_l, .previewlarge, #preview) img { filter: none; }
    html[data-db-dark] :is(.metacat:hover, .catpp a:hover) { background: #444 !important; }
    html[data-db-dark] :is(hr, table, td) { border-color: #414141 !important; }
    html[data-db-dark] .dl { background-image: none !important; background-color: #303030 !important; border: 1px solid #555 !important; }
    .db-cart-button { display: block !important; box-sizing: border-box !important; min-width: 110px !important; padding: 7px 10px !important; margin: 5px auto 8px !important; border: 1px solid #d4d4d4 !important; border-radius: 6px !important; background: #171717 !important; color: #fafafa !important; font: 500 12px/1.3 'Segoe UI', sans-serif !important; cursor: pointer !important; text-decoration: none !important; }
    .dlbox:has(.db-cart-button) { height: auto !important; min-height: 104px !important; }
    .db-cart-button:hover { background: #333 !important; }
    .db-cart-button:focus-visible { outline: 2px solid #737373 !important; outline-offset: 3px !important; }
    .db-cart-button[data-added] { background: #f5f5f5 !important; color: #404040 !important; }
    html[data-db-dark] .db-cart-button { background: #f5f5f5 !important; color: #171717 !important; border-color: #737373 !important; }
    html[data-db-dark] .db-cart-button[data-added] { background: #303030 !important; color: #d4d4d4 !important; }
  `;
  function applyTheme() {
    document.documentElement.toggleAttribute('data-db-adblock', adblock);
    document.documentElement.toggleAttribute('data-db-dark', theme === 'dark' || (theme === 'system' && media.matches));
    if (!document.getElementById('dafont-browser-theme')) {
      const style = document.createElement('style'); style.id = 'dafont-browser-theme'; style.textContent = css;
      (document.head || document.documentElement).append(style);
    }
  }
  function metadata(anchor, id) {
    const box = anchor.closest('.dlbox') || anchor.parentElement;
    let preceding = box;
    let title = ''; let license = '';
    for (let i = 0; preceding && i < 10; i++, preceding = preceding.previousElementSibling) {
      if (preceding.matches('.lv2right')) license = preceding.querySelector('a[href*="copyright"]')?.textContent?.trim() || '';
      if (preceding.matches('.lv1left')) { title = preceding.querySelector('strong')?.textContent?.trim() || ''; break; }
    }
    return { name: title || document.querySelector('h1')?.textContent?.trim() || id.replaceAll('_', ' '), license };
  }
  function add(anchor, id) {
    const data = metadata(anchor, id);
    if (window.chrome?.webview) {
      window.chrome.webview.postMessage(JSON.stringify({ dafontBrowser: 'add', id, ...data }));
      return;
    }
    const target = new URL(`dafont-cart://add/${id}`);
    target.searchParams.set('name', data.name); target.searchParams.set('license', data.license);
    location.href = target.href;
  }
  function enhance() {
    applyTheme();
    document.querySelectorAll('a[href*="/dl/?f="]').forEach(anchor => {
      let url; try { url = new URL(anchor.href, location.href); } catch { return; }
      if (!['dl.dafont.com', 'www.dafont.com', 'dafont.com'].includes(url.hostname)) return;
      const id = url.searchParams.get('f'); if (!id || !/^[a-z0-9_]{1,160}$/.test(id)) return;
      if (!anchor.dataset.dbEnhanced) {
        anchor.dataset.dbEnhanced = 'true';
        // Native Download also queues the pack, keeping every download inside the app.
        anchor.addEventListener('click', event => { event.preventDefault(); add(anchor, id); });
        const button = document.createElement('button'); button.type = 'button'; button.className = 'db-cart-button'; button.dataset.fontId = id;
        button.addEventListener('click', () => add(anchor, id));
        anchor.insertAdjacentElement('afterend', button);
      }
    });
    document.querySelectorAll('.db-cart-button').forEach(button => {
      const added = selected.has(button.dataset.fontId);
      const text = added ? 'Added to collection' : '+ Add to collection';
      if (button.textContent !== text) button.textContent = text;
      button.toggleAttribute('data-added', added);
      button.setAttribute('aria-label', `${added ? 'In collection' : 'Add to collection'}: ${button.dataset.fontId.replaceAll('_', ' ')}`);
    });
  }
  window.__dafontBrowserSync = (nextTheme, ids, blockAds = true) => { theme = nextTheme; selected = new Set(ids); adblock = blockAds; enhance(); };
  media.addEventListener('change', applyTheme);
  let scheduled = false;
  function schedule() { if (!scheduled) { scheduled = true; requestAnimationFrame(() => { scheduled = false; enhance(); }); } }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', enhance, { once: true }); else enhance();
  const observer = new MutationObserver(records => { if (records.some(r => [...r.addedNodes].some(n => n.nodeType === 1 && !n.classList?.contains('db-cart-button')))) schedule(); });
  observer.observe(document.documentElement, { childList: true, subtree: true });
})();

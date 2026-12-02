import { useEffect, type RefObject } from 'react';

export function useInertiaScroll(ref: RefObject<HTMLElement | null>, enabled: boolean) {
  useEffect(() => {
    const element = ref.current;
    if (!element) return;
    const motion = matchMedia('(prefers-reduced-motion: reduce)');
    let frame = 0; let target = element.scrollTop; let lastTime = 0;
    const stop = () => { cancelAnimationFrame(frame); frame = 0; target = element.scrollTop; };
    const tick = (time: number) => {
      const delta = Math.min(40, time - lastTime || 16); lastTime = time;
      target = Math.max(0, Math.min(target, element.scrollHeight - element.clientHeight));
      const distance = target - element.scrollTop;
      if (Math.abs(distance) < .7) { element.scrollTop = target; frame = 0; return; }
      const before = element.scrollTop;
      element.scrollTop += distance * (1 - Math.exp(-delta / 65));
      if (element.scrollTop === before) { element.scrollTop = target; frame = 0; return; }
      frame = requestAnimationFrame(tick);
    };
    const wheel = (event: WheelEvent) => {
      if (!enabled || motion.matches || event.ctrlKey || event.shiftKey || Math.abs(event.deltaX) > 0 || !event.deltaY) return;
      // Let precision trackpads keep their own inertia; only soften coarse wheel steps.
      if (event.deltaMode === 0 && Math.abs(event.deltaY) < 40) { stop(); return; }
      const nested = (event.target as HTMLElement).closest('.font-preview-viewport');
      if (nested && nested.scrollWidth > nested.clientWidth && event.shiftKey) return;
      const amount = event.deltaY * (event.deltaMode === 1 ? 20 : event.deltaMode === 2 ? element.clientHeight : 1);
      const max = element.scrollHeight - element.clientHeight;
      const next = Math.max(0, Math.min(max, (frame ? target : element.scrollTop) + amount));
      if (!frame && next === element.scrollTop) return;
      event.preventDefault(); target = next;
      if (!frame) { lastTime = performance.now(); frame = requestAnimationFrame(tick); }
    };
    const key = (event: KeyboardEvent) => { if (['ArrowUp','ArrowDown','PageUp','PageDown','Home','End',' '].includes(event.key)) stop(); };
    element.addEventListener('wheel', wheel, { passive: false });
    element.addEventListener('pointerdown', stop); element.addEventListener('keydown', key); motion.addEventListener('change', stop);
    return () => { stop(); element.removeEventListener('wheel', wheel); element.removeEventListener('pointerdown', stop); element.removeEventListener('keydown', key); motion.removeEventListener('change', stop); };
  }, [ref, enabled]);
}

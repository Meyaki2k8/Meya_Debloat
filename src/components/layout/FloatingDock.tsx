import React, { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { SlidersHorizontal, Package, Trash2, Rocket, History } from 'lucide-react';
import type { NavigationTab, Language } from '../../types';

interface FloatingDockProps {
  currentTab: NavigationTab;
  onTabChange: (tab: NavigationTab, isScrubbing?: boolean) => void;
  onScrubEnd?: (finalTab: NavigationTab, changedFromStart: boolean) => void;
  lang: Language;
}

interface DockItemConfig {
  id: NavigationTab;
  labelVi: string;
  labelEn: string;
  icon: React.ComponentType<{ className?: string }>;
}

const DOCK_ITEMS: DockItemConfig[] = [
  {
    id: 'debloat',
    labelVi: 'Dọn dẹp',
    labelEn: 'Debloat',
    icon: SlidersHorizontal,
  },
  {
    id: 'apps',
    labelVi: 'Ứng dụng',
    labelEn: 'Apps',
    icon: Package,
  },
  {
    id: 'cleaner',
    labelVi: 'Dọn rác',
    labelEn: 'Cleaner',
    icon: Trash2,
  },
  {
    id: 'startup',
    labelVi: 'Khởi động',
    labelEn: 'Startup',
    icon: Rocket,
  },
  {
    id: 'restore',
    labelVi: 'Khôi phục',
    labelEn: 'Restore',
    icon: History,
  },
];

const SCRUB_THRESHOLD_PX = 5;

interface PillMetrics {
  left: number;
  width: number;
}

interface DragState {
  active: boolean;
  pointerId: number;
  startX: number;
  scrubbing: boolean;
  grabOffsetX: number;
  startWidth: number;
  startTab: NavigationTab;
  lastEmittedTab: NavigationTab;
}

export const FloatingDock: React.FC<FloatingDockProps> = ({
  currentTab,
  onTabChange,
  onScrubEnd,
  lang,
}) => {
  const navRef = useRef<HTMLElement>(null);
  const buttonRefs = useRef<Record<NavigationTab, HTMLButtonElement | null>>({
    debloat: null,
    apps: null,
    cleaner: null,
    startup: null,
    restore: null,
  });

  const [pillRect, setPillRect] = useState<PillMetrics | null>(null);
  const [scrubLeft, setScrubLeft] = useState<number | null>(null);
  const [isScrubbing, setIsScrubbing] = useState(false);
  const [canAnimate, setCanAnimate] = useState(false);

  const suppressNextClickRef = useRef(false);
  const clearClickTimerRef = useRef<number | null>(null);
  const dragRef = useRef<DragState>({
    active: false,
    pointerId: -1,
    startX: 0,
    scrubbing: false,
    grabOffsetX: 0,
    startWidth: 100,
    startTab: 'debloat',
    lastEmittedTab: 'debloat',
  });

  const measureActivePill = useCallback(() => {
    const activeButton = buttonRefs.current[currentTab];
    if (!activeButton) return;

    const nextLeft = activeButton.offsetLeft;
    const nextWidth = activeButton.offsetWidth;

    setPillRect((prev) => {
      if (prev && prev.left === nextLeft && prev.width === nextWidth) {
        return prev;
      }
      return { left: nextLeft, width: nextWidth };
    });
  }, [currentTab]);

  useLayoutEffect(() => {
    measureActivePill();
  }, [measureActivePill, lang]);

  useEffect(() => {
    const navEl = navRef.current;
    if (!navEl) return;

    const rafId = requestAnimationFrame(() => {
      setCanAnimate(true);
    });

    const observer = new ResizeObserver(() => {
      measureActivePill();
    });

    observer.observe(navEl);
    for (const item of DOCK_ITEMS) {
      const btn = buttonRefs.current[item.id];
      if (btn) {
        observer.observe(btn);
      }
    }

    return () => {
      cancelAnimationFrame(rafId);
      observer.disconnect();
    };
  }, [measureActivePill]);

  useEffect(() => {
    return () => {
      if (clearClickTimerRef.current !== null) {
        window.clearTimeout(clearClickTimerRef.current);
      }
    };
  }, []);

  const findTabAtCenter = useCallback((centerX: number): NavigationTab => {
    let bestTab = dragRef.current.lastEmittedTab;
    let bestDistance = Number.POSITIVE_INFINITY;

    for (const item of DOCK_ITEMS) {
      const btn = buttonRefs.current[item.id];
      if (!btn) continue;
      const start = btn.offsetLeft;
      const end = start + btn.offsetWidth;
      if (centerX >= start && centerX <= end) {
        return item.id;
      }
      const btnCenter = start + btn.offsetWidth / 2;
      const dist = Math.abs(centerX - btnCenter);
      if (dist < bestDistance) {
        bestDistance = dist;
        bestTab = item.id;
      }
    }

    return bestTab;
  }, []);

  const updateScrubPosition = (clientX: number) => {
    const navEl = navRef.current;
    const firstBtn = buttonRefs.current[DOCK_ITEMS[0].id];
    const lastBtn = buttonRefs.current[DOCK_ITEMS[DOCK_ITEMS.length - 1].id];
    if (!navEl || !firstBtn || !lastBtn) return;

    const navRect = navEl.getBoundingClientRect();
    const localX = clientX - navRect.left - navEl.clientLeft;

    const minLeft = firstBtn.offsetLeft;
    const rightEdge = lastBtn.offsetLeft + lastBtn.offsetWidth;
    const minCenter = firstBtn.offsetLeft + firstBtn.offsetWidth / 2;
    const maxCenter = lastBtn.offsetLeft + lastBtn.offsetWidth / 2;

    const { grabOffsetX, startWidth } = dragRef.current;
    const hitCenter = Math.max(
      minCenter,
      Math.min(maxCenter, localX - grabOffsetX + startWidth / 2)
    );

    const hoveredTab = findTabAtCenter(hitCenter);
    if (hoveredTab !== dragRef.current.lastEmittedTab) {
      dragRef.current.lastEmittedTab = hoveredTab;
      onTabChange(hoveredTab, true);
    }

    const activeBtn = buttonRefs.current[hoveredTab];
    const activeWidth = activeBtn?.offsetWidth ?? startWidth;
    const scaledGrabOffset =
      startWidth > 0 ? (grabOffsetX / startWidth) * activeWidth : grabOffsetX;
    const maxLeft = Math.max(minLeft, rightEdge - activeWidth);
    const nextScrubLeft = Math.max(
      minLeft,
      Math.min(maxLeft, localX - scaledGrabOffset)
    );

    setScrubLeft(nextScrubLeft);
  };

  const finishScrub = (pointerId: number) => {
    const drag = dragRef.current;
    if (!drag.active || drag.pointerId !== pointerId) return;

    const wasScrubbing = drag.scrubbing;
    const changedFromStart = drag.lastEmittedTab !== drag.startTab;
    const finalTab = drag.lastEmittedTab;

    drag.active = false;
    drag.pointerId = -1;
    drag.scrubbing = false;

    const navEl = navRef.current;
    if (navEl) {
      try {
        if (navEl.hasPointerCapture(pointerId)) {
          navEl.releasePointerCapture(pointerId);
        }
      } catch {
        // Ignore if pointer capture is no longer active
      }
    }

    if (wasScrubbing) {
      setIsScrubbing(false);
      setScrubLeft(null);
      onScrubEnd?.(finalTab, changedFromStart);
      if (clearClickTimerRef.current !== null) {
        window.clearTimeout(clearClickTimerRef.current);
      }
      clearClickTimerRef.current = window.setTimeout(() => {
        suppressNextClickRef.current = false;
        clearClickTimerRef.current = null;
      }, 0);
    }
  };

  const handlePointerDown = (e: React.PointerEvent<HTMLElement>) => {
    if (e.button !== 0) return;
    const navEl = navRef.current;
    const activeBtn = buttonRefs.current[currentTab];
    if (!navEl || !activeBtn || !pillRect) return;
    if (!activeBtn.contains(e.target as Node)) return;

    const activeRect = activeBtn.getBoundingClientRect();
    dragRef.current = {
      active: true,
      pointerId: e.pointerId,
      startX: e.clientX,
      scrubbing: false,
      grabOffsetX: e.clientX - activeRect.left,
      startWidth: activeRect.width,
      startTab: currentTab,
      lastEmittedTab: currentTab,
    };
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLElement>) => {
    const drag = dragRef.current;
    if (!drag.active || drag.pointerId !== e.pointerId) return;

    if (!drag.scrubbing) {
      if (Math.abs(e.clientX - drag.startX) <= SCRUB_THRESHOLD_PX) {
        return;
      }
      drag.scrubbing = true;
      suppressNextClickRef.current = true;
      setIsScrubbing(true);

      const navEl = navRef.current;
      if (navEl) {
        try {
          navEl.setPointerCapture(e.pointerId);
        } catch {
          // Ignore if element cannot capture pointer
        }
      }
    }

    updateScrubPosition(e.clientX);
  };

  const handlePointerUp = (e: React.PointerEvent<HTMLElement>) => {
    finishScrub(e.pointerId);
  };

  const handlePointerCancel = (e: React.PointerEvent<HTMLElement>) => {
    finishScrub(e.pointerId);
  };

  const handleLostPointerCapture = (e: React.PointerEvent<HTMLElement>) => {
    finishScrub(e.pointerId);
  };

  const renderedLeft =
    isScrubbing && scrubLeft !== null ? scrubLeft : (pillRect?.left ?? 0);

  return (
    <div className="fixed bottom-5 left-1/2 -translate-x-1/2 z-40">
      {/* Subtle Ambient Glow behind the Dock */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -inset-x-10 -inset-y-3 rounded-full dock-ambient-glow blur-xl"
      />

      {/* Frosted Glass Dock with Horizontal Liquid Glass Pointer Scrubbing */}
      <nav
        ref={navRef}
        aria-label={lang === 'vi' ? 'Điều hướng chính' : 'Primary Navigation'}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerCancel}
        onLostPointerCapture={handleLostPointerCapture}
        onClickCapture={(e) => {
          if (suppressNextClickRef.current) {
            e.preventDefault();
            e.stopPropagation();
            suppressNextClickRef.current = false;
          }
        }}
        className={`relative flex items-center gap-1.5 bg-[#111216]/85 backdrop-blur-2xl border border-white/8 rounded-2xl px-2.5 py-2 shadow-[inset_0_1px_0_rgba(255,255,255,0.08),0_20px_50px_rgba(0,0,0,0.7)] select-none touch-none ${
          isScrubbing ? 'cursor-grabbing' : 'cursor-default'
        }`}
      >
        {/* Shared Sliding Liquid Glass Pill + Sky Indicator */}
        {pillRect && (
          <div
            aria-hidden="true"
            className={`pointer-events-none absolute top-2 bottom-2 left-0 z-0 rounded-xl border ${
              isScrubbing
                ? 'bg-white/14 border-white/20 scale-105 dock-sliding-pill-scrub'
                : `bg-white/10 border-white/10 scale-100 ${
                    canAnimate ? 'dock-sliding-pill' : ''
                  }`
            }`}
            style={{
              width: `${pillRect.width}px`,
              transform: `translate3d(${renderedLeft}px, 0, 0)`,
            }}
          >
            <span className="absolute bottom-1 left-1/2 -translate-x-1/2 w-8 h-0.75 rounded-full bg-sky-400 shadow-[0_0_8px_rgba(56,189,248,0.45)]" />
          </div>
        )}

        {DOCK_ITEMS.map((item) => {
          const Icon = item.icon;
          const isActive = currentTab === item.id;
          const label = lang === 'vi' ? item.labelVi : item.labelEn;

          return (
            <button
              key={item.id}
              ref={(el) => {
                buttonRefs.current[item.id] = el;
              }}
              type="button"
              onClick={() => onTabChange(item.id, false)}
              aria-current={isActive ? 'page' : undefined}
              className={`group relative z-10 flex items-center gap-2 px-3.5 pt-2 pb-3 rounded-xl text-xs font-medium whitespace-nowrap motion-interactive active:scale-96 ${
                isActive
                  ? 'text-white cursor-grab active:cursor-grabbing'
                  : `text-zinc-400 hover:text-white hover:bg-white/5 ${
                      isScrubbing ? 'cursor-grabbing' : 'cursor-pointer'
                    }`
              }`}
            >
              <Icon
                className={`w-4 h-4 shrink-0 motion-interactive ${
                  isActive ? 'text-white' : 'text-zinc-400 group-hover:text-white'
                }`}
              />
              <span>{label}</span>
            </button>
          );
        })}
      </nav>
    </div>
  );
};

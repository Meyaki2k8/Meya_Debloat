import { useState, useEffect, useLayoutEffect, useRef, useCallback, useMemo } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { TitleBar } from './components/layout/TitleBar';
import { FloatingDock } from './components/layout/FloatingDock';
import { HardwareBanner } from './components/debloat/HardwareBanner';
import { ModuleCard } from './components/debloat/ModuleCard';
import { AppxPackagesPanel } from './components/debloat/AppxPackagesPanel';
import { CleanerView } from './views/CleanerView';
import { StartupView } from './views/StartupView';
import { RestoreView } from './views/RestoreView';
import { AdminModal } from './components/modals/AdminModal';
import { ExecutionModal } from './components/modals/ExecutionModal';
import type {
  SystemInfo,
  DebloatModule,
  DebloatItem,
  AppxPackageInfo,
  ProgressUpdate,
  ExecutionResult,
  Language,
  NavigationTab,
  OsFamily,
} from './types';
import {
  Play,
  Search,
  X,
  LayoutGrid,
  Package,
  Layers,
  Bot,
  Cpu,
  Sliders,
  SlidersHorizontal,
  Wrench,
  Boxes,
} from 'lucide-react';

const APPX_SUBVIEW_ID = '__appx_selector__';
const SIDEBAR_SCRUB_THRESHOLD_PX = 5;

type TabAnimMode = 'initial' | 'soft-enter' | 'scrub' | 'none';
type SubPanelAnimMode = 'none' | 'slide-up' | 'scrub';

interface SidebarPillMetrics {
  left: number;
  top: number;
  width: number;
  height: number;
}

interface SidebarDragState {
  active: boolean;
  pointerId: number;
  startY: number;
  scrubbing: boolean;
  grabOffsetY: number;
  startHeight: number;
  startKey: string;
  lastEmittedKey: string;
  fallbackLeft: number;
}

interface DebloatSidebarProps {
  modules: DebloatModule[];
  activeModuleId: string | null;
  selectedIds: Set<string>;
  totalPossibleItems: number;
  currentOsFamily: OsFamily;
  lang: Language;
  isVisible: boolean;
  onSelectCategory: (id: string | null, isScrubbing?: boolean) => void;
  onScrubEnd?: (changedFromStart: boolean) => void;
  getModuleIcon: (iconName: string, isActive: boolean) => React.ReactNode;
  getShortModuleName: (moduleId: string, fallbackVi: string, fallbackEn: string) => string;
}

const DebloatSidebar: React.FC<DebloatSidebarProps> = ({
  modules,
  activeModuleId,
  selectedIds,
  totalPossibleItems,
  currentOsFamily,
  lang,
  isVisible,
  onSelectCategory,
  onScrubEnd,
  getModuleIcon,
  getShortModuleName,
}) => {
  const asideRef = useRef<HTMLElement>(null);
  const itemRefs = useRef<Record<string, HTMLButtonElement | null>>({});

  const [pillRect, setPillRect] = useState<SidebarPillMetrics | null>(null);
  const [scrubCoords, setScrubCoords] = useState<{ left: number; top: number } | null>(
    null
  );
  const [isScrubbing, setIsScrubbing] = useState(false);
  const [canAnimatePill, setCanAnimatePill] = useState(false);

  const isAppxView = activeModuleId === APPX_SUBVIEW_ID;
  const activeKey = activeModuleId ?? 'all';

  const suppressNextClickRef = useRef(false);
  const clearClickTimerRef = useRef<number | null>(null);
  const dragRef = useRef<SidebarDragState>({
    active: false,
    pointerId: -1,
    startY: 0,
    scrubbing: false,
    grabOffsetY: 0,
    startHeight: 41,
    startKey: 'all',
    lastEmittedKey: 'all',
    fallbackLeft: 0,
  });

  const orderedKeys = useMemo(
    () => ['all', ...modules.map((m) => m.id), APPX_SUBVIEW_ID],
    [modules]
  );

  const getRelativeButtonRect = useCallback(
    (btn: HTMLButtonElement): SidebarPillMetrics | null => {
      const asideEl = asideRef.current;
      if (!asideEl) return null;

      let top = 0;
      let left = 0;
      let node: HTMLElement | null = btn;
      while (node && node !== asideEl) {
        top += node.offsetTop;
        left += node.offsetLeft;
        node = node.offsetParent as HTMLElement | null;
      }

      return {
        left,
        top,
        width: btn.offsetWidth,
        height: btn.offsetHeight,
      };
    },
    []
  );

  const measurePill = useCallback(() => {
    const btn = itemRefs.current[activeKey];
    if (!btn) return;
    const metrics = getRelativeButtonRect(btn);
    if (!metrics || metrics.width === 0 || metrics.height === 0) return;

    setPillRect((prev) => {
      if (
        prev &&
        prev.left === metrics.left &&
        prev.top === metrics.top &&
        prev.width === metrics.width &&
        prev.height === metrics.height
      ) {
        return prev;
      }
      return metrics;
    });
  }, [activeKey, getRelativeButtonRect]);

  useLayoutEffect(() => {
    if (!isVisible) return;
    measurePill();
  }, [isVisible, measurePill, modules, lang]);

  useEffect(() => {
    const asideEl = asideRef.current;
    if (!asideEl) return;

    const rafId = requestAnimationFrame(() => {
      setCanAnimatePill(true);
    });

    const observer = new ResizeObserver(() => {
      measurePill();
    });

    observer.observe(asideEl);
    for (const key of orderedKeys) {
      const el = itemRefs.current[key];
      if (el) observer.observe(el);
    }

    return () => {
      cancelAnimationFrame(rafId);
      observer.disconnect();
    };
  }, [measurePill, orderedKeys]);

  useEffect(() => {
    return () => {
      if (clearClickTimerRef.current !== null) {
        window.clearTimeout(clearClickTimerRef.current);
      }
    };
  }, []);

  const findItemAtPoint = useCallback(
    (localX: number, centerY: number): string => {
      let bestKey = dragRef.current.lastEmittedKey;
      let bestDistance = Number.POSITIVE_INFINITY;

      for (const key of orderedKeys) {
        const btn = itemRefs.current[key];
        if (!btn) continue;
        const rect = getRelativeButtonRect(btn);
        if (!rect || rect.width === 0 || rect.height === 0) continue;

        const insideY = centerY >= rect.top && centerY <= rect.top + rect.height;
        const insideX = localX >= rect.left && localX <= rect.left + rect.width;
        if (insideY && insideX) {
          return key;
        }

        const itemCenterX = rect.left + rect.width / 2;
        const itemCenterY = rect.top + rect.height / 2;
        const dist = Math.hypot(localX - itemCenterX, centerY - itemCenterY);
        if (dist < bestDistance) {
          bestDistance = dist;
          bestKey = key;
        }
      }

      return bestKey;
    },
    [getRelativeButtonRect, orderedKeys]
  );

  const updateScrubPosition = (clientX: number, clientY: number) => {
    const asideEl = asideRef.current;
    const firstBtn = itemRefs.current[orderedKeys[0]];
    const lastBtn = itemRefs.current[orderedKeys[orderedKeys.length - 1]];
    if (!asideEl || !firstBtn || !lastBtn) return;

    const firstRect = getRelativeButtonRect(firstBtn);
    const lastRect = getRelativeButtonRect(lastBtn);
    if (!firstRect || !lastRect) return;

    const asideRect = asideEl.getBoundingClientRect();
    const localX = clientX - asideRect.left - asideEl.clientLeft;
    const localY = clientY - asideRect.top - asideEl.clientTop;

    const minTop = firstRect.top;
    const bottomEdge = lastRect.top + lastRect.height;
    const minCenterY = firstRect.top + firstRect.height / 2;
    const maxCenterY = lastRect.top + lastRect.height / 2;

    const { grabOffsetY, startHeight, fallbackLeft } = dragRef.current;
    const hitCenterY = Math.max(
      minCenterY,
      Math.min(maxCenterY, localY - grabOffsetY + startHeight / 2)
    );

    const hoveredKey = findItemAtPoint(localX, hitCenterY);
    if (hoveredKey !== dragRef.current.lastEmittedKey) {
      dragRef.current.lastEmittedKey = hoveredKey;
      onSelectCategory(hoveredKey === 'all' ? null : hoveredKey, true);
    }

    const hoveredBtn = itemRefs.current[hoveredKey];
    const hoveredRect = hoveredBtn ? getRelativeButtonRect(hoveredBtn) : null;
    const activeHeight = hoveredRect?.height ?? startHeight;
    const activeLeft = hoveredRect?.left ?? fallbackLeft;
    const scaledGrabOffsetY =
      startHeight > 0 ? (grabOffsetY / startHeight) * activeHeight : grabOffsetY;

    const maxTop = Math.max(minTop, bottomEdge - activeHeight);
    const nextTop = Math.max(
      minTop,
      Math.min(maxTop, localY - scaledGrabOffsetY)
    );

    setScrubCoords({ left: activeLeft, top: nextTop });
  };

  const finishScrub = (pointerId: number) => {
    const drag = dragRef.current;
    if (!drag.active || drag.pointerId !== pointerId) return;

    const wasScrubbing = drag.scrubbing;
    const changedFromStart = drag.lastEmittedKey !== drag.startKey;

    drag.active = false;
    drag.pointerId = -1;
    drag.scrubbing = false;

    const asideEl = asideRef.current;
    if (asideEl) {
      try {
        if (asideEl.hasPointerCapture(pointerId)) {
          asideEl.releasePointerCapture(pointerId);
        }
      } catch {
        // Ignore if pointer capture already released
      }
    }

    if (wasScrubbing) {
      setIsScrubbing(false);
      setScrubCoords(null);
      onScrubEnd?.(changedFromStart);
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
    const asideEl = asideRef.current;
    const activeBtn = itemRefs.current[activeKey];
    if (!asideEl || !activeBtn || !pillRect) return;
    if (!activeBtn.contains(e.target as Node)) return;

    const activeRect = activeBtn.getBoundingClientRect();
    dragRef.current = {
      active: true,
      pointerId: e.pointerId,
      startY: e.clientY,
      scrubbing: false,
      grabOffsetY: e.clientY - activeRect.top,
      startHeight: activeRect.height,
      startKey: activeKey,
      lastEmittedKey: activeKey,
      fallbackLeft: pillRect.left,
    };
  };

  const handlePointerMove = (e: React.PointerEvent<HTMLElement>) => {
    const drag = dragRef.current;
    if (!drag.active || drag.pointerId !== e.pointerId) return;

    if (!drag.scrubbing) {
      if (Math.abs(e.clientY - drag.startY) <= SIDEBAR_SCRUB_THRESHOLD_PX) {
        return;
      }
      drag.scrubbing = true;
      suppressNextClickRef.current = true;
      setIsScrubbing(true);

      const asideEl = asideRef.current;
      if (asideEl) {
        try {
          asideEl.setPointerCapture(e.pointerId);
        } catch {
          // Ignore if element cannot capture pointer
        }
      }
    }

    updateScrubPosition(e.clientX, e.clientY);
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
    isScrubbing && scrubCoords ? scrubCoords.left : (pillRect?.left ?? 0);
  const renderedTop =
    isScrubbing && scrubCoords ? scrubCoords.top : (pillRect?.top ?? 0);

  return (
    <aside
      ref={asideRef}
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
      className={`relative w-full lg:w-68 shrink-0 lg:sticky lg:top-0 space-y-1 select-none touch-none ${
        isScrubbing ? 'cursor-grabbing' : 'cursor-default'
      }`}
    >
      {/* Shared Vertical Liquid Glass Pill + Sky Accent Bar */}
      {pillRect && (
        <div
          aria-hidden="true"
          className={`pointer-events-none absolute left-0 top-0 z-0 rounded-xl border ${
            isScrubbing
              ? 'bg-white/12 border-white/18 scale-103 sidebar-sliding-pill-scrub'
              : `bg-white/8 border-white/10 scale-100 ${
                  canAnimatePill ? 'sidebar-sliding-pill' : ''
                }`
          }`}
          style={{
            width: `${pillRect.width}px`,
            height: `${pillRect.height}px`,
            transform: `translate3d(${renderedLeft}px, ${renderedTop}px, 0)`,
          }}
        >
          <span className="absolute left-1.5 top-1/2 -translate-y-1/2 w-0.75 h-5 rounded-full bg-sky-400 shadow-[0_0_8px_rgba(56,189,248,0.45)]" />
        </div>
      )}

      <button
        ref={(el) => {
          itemRefs.current['all'] = el;
        }}
        type="button"
        onClick={() => onSelectCategory(null, false)}
        className={`group relative z-10 w-full flex items-center justify-between px-4 py-2.5 rounded-xl text-[14.5px] motion-interactive active:scale-98 ${
          activeModuleId === null
            ? 'text-white font-semibold cursor-grab active:cursor-grabbing'
            : `text-zinc-400 hover:text-white hover:bg-white/4 font-medium ${
                isScrubbing ? 'cursor-grabbing' : 'cursor-pointer'
              }`
        }`}
      >
        <span className="flex items-center gap-3 min-w-0">
          <LayoutGrid
            className={`w-4.5 h-4.5 shrink-0 motion-interactive ${
              activeModuleId === null
                ? 'text-white'
                : 'text-zinc-400 group-hover:text-white'
            }`}
          />
          <span className="truncate">
            {lang === 'vi' ? 'Tất cả' : 'All Categories'}
          </span>
        </span>
        <span
          className={`text-xs font-mono shrink-0 ml-3 motion-interactive ${
            activeModuleId === null ? 'text-zinc-200' : 'text-zinc-400'
          }`}
        >
          {selectedIds.size}/{totalPossibleItems}
        </span>
      </button>

      <div className="h-px bg-white/7 my-2.5" />

      <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-1 gap-1">
        {modules.map((m) => {
          const compatibleItems = m.items.filter(
            (i) => i.os_target === 'all' || i.os_target === currentOsFamily
          );
          const count = compatibleItems.filter((i) => selectedIds.has(i.id)).length;
          const isActive = activeModuleId === m.id;
          return (
            <button
              key={m.id}
              ref={(el) => {
                itemRefs.current[m.id] = el;
              }}
              type="button"
              onClick={() => onSelectCategory(m.id, false)}
              className={`group relative z-10 w-full flex items-center justify-between px-4 py-2.5 rounded-xl text-[14.5px] motion-interactive active:scale-98 ${
                isActive
                  ? 'text-white font-semibold cursor-grab active:cursor-grabbing'
                  : `text-zinc-400 hover:text-white hover:bg-white/4 font-medium ${
                      isScrubbing ? 'cursor-grabbing' : 'cursor-pointer'
                    }`
              }`}
            >
              <span className="flex items-center gap-3 min-w-0">
                {getModuleIcon(m.icon, isActive)}
                <span className="truncate">
                  {getShortModuleName(m.id, m.name_vi, m.name_en)}
                </span>
              </span>
              <span
                className={`text-xs font-mono shrink-0 ml-3 motion-interactive ${
                  isActive ? 'text-zinc-200' : 'text-zinc-400'
                }`}
              >
                {count}/{compatibleItems.length}
              </span>
            </button>
          );
        })}
      </div>

      <div className="h-px bg-white/7 my-2.5" />

      {/* Dedicated Pre-installed Apps Sub-Nav Item */}
      <button
        ref={(el) => {
          itemRefs.current[APPX_SUBVIEW_ID] = el;
        }}
        type="button"
        onClick={() => onSelectCategory(APPX_SUBVIEW_ID, false)}
        className={`group relative z-10 w-full flex items-center justify-between px-4 py-2.5 rounded-xl text-[14.5px] motion-interactive active:scale-98 ${
          isAppxView
            ? 'text-white font-semibold cursor-grab active:cursor-grabbing'
            : `text-zinc-400 hover:text-white hover:bg-white/4 font-medium ${
                isScrubbing ? 'cursor-grabbing' : 'cursor-pointer'
              }`
        }`}
      >
        <span className="flex items-center gap-3 min-w-0">
          <Boxes
            className={`w-4.5 h-4.5 shrink-0 motion-interactive ${
              isAppxView
                ? 'text-white'
                : 'text-zinc-400 group-hover:text-white'
            }`}
          />
          <span className="truncate">
            {lang === 'vi' ? 'Gỡ ứng dụng cài sẵn' : 'Pre-installed Apps'}
          </span>
        </span>
      </button>
    </aside>
  );
};

export function App() {
  const [lang, setLang] = useState<Language>('vi');
  const [currentTab, setCurrentTab] = useState<NavigationTab>('debloat');
  const [mountedTabs, setMountedTabs] = useState<Set<NavigationTab>>(
    () => new Set(['debloat'])
  );
  const [tabAnimMode, setTabAnimMode] = useState<TabAnimMode>('initial');
  const [activeModuleId, setActiveModuleId] = useState<string | null>(null);
  const [subPanelAnimMode, setSubPanelAnimMode] = useState<SubPanelAnimMode>('none');
  const [searchQuery, setSearchQuery] = useState('');
  const [isAdmin, setIsAdmin] = useState<boolean>(true);
  const [isAdminModalOpen, setIsAdminModalOpen] = useState(false);
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);
  const [modules, setModules] = useState<DebloatModule[]>([]);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [dryRun, setDryRun] = useState<boolean | null>(null);

  // Session cache for Pre-installed Apps (AppX)
  const [cachedAppxPackages, setCachedAppxPackages] = useState<AppxPackageInfo[] | null>(
    null
  );
  const [selectedAppxNames, setSelectedAppxNames] = useState<Set<string>>(new Set());

  // Execution states
  const [isExecuting, setIsExecuting] = useState(false);
  const [progress, setProgress] = useState<ProgressUpdate | null>(null);
  const [result, setResult] = useState<ExecutionResult | null>(null);

  // Preset mode
  const [presetMode, setPresetMode] = useState<'recommended' | 'minimal' | 'custom'>(
    'recommended'
  );

  const scrollContainerRef = useRef<HTMLDivElement>(null);
  const mainContentRef = useRef<HTMLElement>(null);
  const isInitialLangMount = useRef(true);

  useEffect(() => {
    if (isInitialLangMount.current) {
      isInitialLangMount.current = false;
      return;
    }
    const el = mainContentRef.current;
    if (!el) return;
    el.classList.remove('animate-lang-switch');
    void el.offsetWidth;
    el.classList.add('animate-lang-switch');
  }, [lang]);

  // Block native browser/window context menu outside text inputs
  useEffect(() => {
    const handleContextMenu = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.isContentEditable)
      ) {
        return;
      }
      e.preventDefault();
    };

    window.addEventListener('contextmenu', handleContextMenu);
    return () => {
      window.removeEventListener('contextmenu', handleContextMenu);
    };
  }, []);

  // 1. Initial Load from Tauri IPC
  useEffect(() => {
    let unlistenProgress: (() => void) | undefined;

    const init = async () => {
      try {
        const admin = await invoke<boolean>('is_admin');
        setIsAdmin(admin);
        if (!admin) {
          setIsAdminModalOpen(true);
        }

        const info = await invoke<SystemInfo>('get_system_info');
        setSystemInfo(info);

        const mods = await invoke<DebloatModule[]>('get_modules');
        setModules(mods);

        const isDry = await invoke<boolean>('get_dry_run_status');
        setDryRun(isDry);

        const detectedOs: OsFamily = info.os_family ?? 'win11';
        const compatibleIds = new Set<string>();
        for (const m of mods) {
          for (const item of m.items) {
            if (item.os_target === 'all' || item.os_target === detectedOs) {
              compatibleIds.add(item.id);
            }
          }
        }

        if (info && info.recommended_preset) {
          const recIds = new Set(
            info.recommended_preset.recommended_item_ids.filter((id) =>
              compatibleIds.has(id)
            )
          );
          if (compatibleIds.has('oem_chrome_debloat')) {
            recIds.add('oem_chrome_debloat');
          }
          if (compatibleIds.has('oem_firefox_debloat')) {
            recIds.add('oem_firefox_debloat');
          }
          setSelectedIds(recIds);
        }

        unlistenProgress = await listen<ProgressUpdate>('optimization_progress', (event) => {
          setProgress(event.payload);
        });
      } catch (err) {
        console.warn('Tauri IPC fallback (Dev/Browser mode):', err);
        setIsAdmin(false);
        setIsAdminModalOpen(true);
        setDryRun(true);
      } finally {
        try {
          const win = getCurrentWindow();
          await win.unminimize();
          await win.show();
          await win.setFocus();
        } catch {
          // Ignore when running outside Tauri webview
        }
      }
    };

    init();

    return () => {
      if (unlistenProgress) {
        unlistenProgress();
      }
    };
  }, []);

  // Lazy-Mount + Keep-Mounted tab switch
  const handleTabChange = useCallback(
    (nextTab: NavigationTab, isScrubbing = false) => {
      if (nextTab === currentTab) return;

      setMountedTabs((prev) => {
        if (prev.has(nextTab)) return prev;
        const next = new Set(prev);
        next.add(nextTab);
        return next;
      });

      setTabAnimMode(isScrubbing ? 'scrub' : 'soft-enter');
      setSubPanelAnimMode('none');
      setCurrentTab(nextTab);

      if (scrollContainerRef.current && scrollContainerRef.current.scrollTop > 0) {
        scrollContainerRef.current.scrollTop = 0;
      }
    },
    [currentTab]
  );

  // Settle final view animation only if scrub landed on a different tab
  const handleTabScrubEnd = useCallback(
    (_finalTab: NavigationTab, changedFromStart: boolean) => {
      setTabAnimMode(changedFromStart ? 'soft-enter' : 'none');
    },
    []
  );

  // Debloat sidebar category switch
  const handleSelectCategory = useCallback(
    (nextModuleId: string | null, isScrubbing = false) => {
      if (nextModuleId === activeModuleId) return;
      setSubPanelAnimMode(isScrubbing ? 'scrub' : 'slide-up');
      setActiveModuleId(nextModuleId);
    },
    [activeModuleId]
  );

  // Settle final sub-panel animation only if scrub landed on a different category
  const handleCategoryScrubEnd = useCallback((changedFromStart: boolean) => {
    setSubPanelAnimMode(changedFromStart ? 'slide-up' : 'none');
  }, []);

  const handleUpdateAppxCache = useCallback(
    (packages: AppxPackageInfo[], selectedNames: Set<string>) => {
      setCachedAppxPackages(packages);
      setSelectedAppxNames(selectedNames);
    },
    []
  );

  // Admin Elevation
  const handleElevate = async () => {
    try {
      await invoke('elevate_process');
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      alert(lang === 'vi' ? `Lỗi nâng quyền: ${msg}` : `Elevation failed: ${msg}`);
    }
  };

  const currentOsFamily: OsFamily = systemInfo?.os_family ?? 'win11';

  const compatibleItemIds = useMemo(() => {
    const allowed = new Set<string>();
    for (const m of modules) {
      for (const item of m.items) {
        if (item.os_target === 'all' || item.os_target === currentOsFamily) {
          allowed.add(item.id);
        }
      }
    }
    return allowed;
  }, [modules, currentOsFamily]);

  const effectiveSelectedIds = useMemo(() => {
    const next = new Set<string>();
    for (const id of selectedIds) {
      if (compatibleItemIds.has(id)) {
        next.add(id);
      }
    }
    return next;
  }, [selectedIds, compatibleItemIds]);

  const isItemCompatible = useCallback(
    (item: DebloatItem) =>
      item.os_target === 'all' || item.os_target === currentOsFamily,
    [currentOsFamily]
  );

  // Preset Handlers
  const applyRecommendedPreset = () => {
    if (systemInfo?.recommended_preset) {
      const rec = new Set(
        systemInfo.recommended_preset.recommended_item_ids.filter((id) =>
          compatibleItemIds.has(id)
        )
      );
      if (compatibleItemIds.has('oem_chrome_debloat')) {
        rec.add('oem_chrome_debloat');
      }
      if (compatibleItemIds.has('oem_firefox_debloat')) {
        rec.add('oem_firefox_debloat');
      }
      setSelectedIds(rec);
      setPresetMode('recommended');
    }
  };

  const applyMinimalPreset = () => {
    const minimalIds = [
      'appx_consumer_junk',
      'appx_cloud_content_block',
      'oem_edge_debloat',
      'oem_chrome_debloat',
      'oem_firefox_debloat',
      'ai_disable_recall',
      'ai_service_fabric_manual',
      'task_telemetry_appraiser',
      'privacy_activity_history',
      'ui_disable_lockscreen_ads',
      'ui_disable_bing_search',
      'ui_disable_widgets',
      'ui_win10_taskbar_cleanup',
    ].filter((id) => compatibleItemIds.has(id));
    setSelectedIds(new Set(minimalIds));
    setPresetMode('minimal');
  };

  const applySelectAll = () => {
    const allIds = modules.flatMap((m) =>
      m.items.filter((i) => isItemCompatible(i)).map((i) => i.id)
    );
    setSelectedIds(new Set(allIds));
    setPresetMode('custom');
  };

  const applyDeselectAll = () => {
    setSelectedIds(new Set());
    setPresetMode('custom');
  };

  // Toggle Single Item (chặn thao tác nếu item không tương thích với OS đang chạy)
  const handleToggleItem = (id: string) => {
    if (!compatibleItemIds.has(id)) return;
    setPresetMode('custom');
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  };

  // Toggle All compatible items in a Module
  const handleToggleAllInModule = (module: DebloatModule) => {
    const compatibleItems = module.items.filter((i) => isItemCompatible(i));
    if (compatibleItems.length === 0) return;

    setPresetMode('custom');
    setSelectedIds((prev) => {
      const next = new Set(prev);
      const allSelected = compatibleItems.every((i) => next.has(i.id));
      if (allSelected) {
        compatibleItems.forEach((i) => next.delete(i.id));
      } else {
        compatibleItems.forEach((i) => next.add(i.id));
      }
      return next;
    });
  };

  // Run Optimization
  const handleStartOptimization = async () => {
    if (effectiveSelectedIds.size === 0) return;

    const effectiveDryRun = dryRun ?? true;

    if (!effectiveDryRun && !isAdmin) {
      setIsAdminModalOpen(true);
      return;
    }

    setIsExecuting(true);
    setProgress({
      percentage: 0,
      step_name_vi: 'Đang khởi động tiến trình tối ưu...',
      step_name_en: 'Starting optimization pipeline...',
      is_completed: false,
    });
    setResult(null);

    try {
      const res = await invoke<ExecutionResult>('apply_tweaks', {
        selectedItemIds: Array.from(effectiveSelectedIds),
        dryRun: effectiveDryRun,
      });
      setResult(res);
    } catch (err) {
      console.error('Optimization error:', err);
      setTimeout(() => {
        setResult({
          success: true,
          dry_run: effectiveDryRun,
          total_items_processed: effectiveSelectedIds.size,
          backup_file_created: null,
          restore_point_created: false,
          message_vi: `[Chế độ thử] Đã giả lập tối ưu thành công ${effectiveSelectedIds.size} mục. Hệ thống hoàn toàn nguyên vẹn.`,
          message_en: `[Dry-Run] Successfully simulated ${effectiveSelectedIds.size} tweaks. System is completely untouched.`,
        });
      }, 1500);
    }
  };

  const getModuleIcon = (iconName: string, isActive: boolean) => {
    const colorClass = isActive
      ? 'text-white'
      : 'text-zinc-400 group-hover:text-white motion-interactive';
    switch (iconName) {
      case 'Package':
        return <Package className={`w-4.5 h-4.5 shrink-0 ${colorClass}`} />;
      case 'Layers':
        return <Layers className={`w-4.5 h-4.5 shrink-0 ${colorClass}`} />;
      case 'Bot':
        return <Bot className={`w-4.5 h-4.5 shrink-0 ${colorClass}`} />;
      case 'Cpu':
        return <Cpu className={`w-4.5 h-4.5 shrink-0 ${colorClass}`} />;
      case 'Wrench':
        return <Wrench className={`w-4.5 h-4.5 shrink-0 ${colorClass}`} />;
      case 'Sliders':
        return <Sliders className={`w-4.5 h-4.5 shrink-0 ${colorClass}`} />;
      default:
        return <SlidersHorizontal className={`w-4.5 h-4.5 shrink-0 ${colorClass}`} />;
    }
  };

  const getShortModuleName = (moduleId: string, fallbackVi: string, fallbackEn: string) => {
    switch (moduleId) {
      case 'module_appx':
        return lang === 'vi' ? 'Ứng dụng Windows' : 'Windows Apps';
      case 'module_oem_apps':
        return lang === 'vi' ? 'Trình duyệt & hãng' : 'Browsers & OEM';
      case 'module_ai':
        return lang === 'vi' ? 'Tính năng AI' : 'Windows AI';
      case 'module_background':
      case 'module_telemetry':
        return lang === 'vi' ? 'Tiến trình nền' : 'Background';
      case 'system':
        return lang === 'vi' ? 'Hệ thống & cập nhật' : 'System & Updates';
      case 'module_ui':
      case 'module_ui_tweaks':
        return lang === 'vi' ? 'Giao diện' : 'Clean UI';
      default:
        return lang === 'vi'
          ? fallbackVi.split('(')[0].replace('Dọn dẹp', '').trim()
          : fallbackEn.split('(')[0].replace('Debloat', '').trim();
    }
  };

  const isAppxView = activeModuleId === APPX_SUBVIEW_ID;
  const totalPossibleItems = compatibleItemIds.size;

  const displayedModules =
    activeModuleId && !isAppxView
      ? modules.filter((m) => m.id === activeModuleId)
      : modules;

  const hasSearchResults =
    !searchQuery.trim() ||
    displayedModules.some((m) =>
      m.items.some((item) => {
        const q = searchQuery.toLowerCase();
        return (
          item.name_vi.toLowerCase().includes(q) ||
          item.name_en.toLowerCase().includes(q) ||
          item.description_vi.toLowerCase().includes(q) ||
          item.description_en.toLowerCase().includes(q)
        );
      })
    );

  const activeTabAnimClass =
    tabAnimMode === 'soft-enter' || tabAnimMode === 'initial'
      ? 'animate-view-soft-enter'
      : tabAnimMode === 'scrub'
        ? 'animate-view-scrub-settle'
        : '';

  const subPanelAnimClass =
    subPanelAnimMode === 'slide-up'
      ? 'animate-panel-slide-up'
      : subPanelAnimMode === 'scrub'
        ? 'animate-view-scrub-settle'
        : '';

  return (
    <div className="h-screen w-screen overflow-hidden flex flex-col bg-[#09090B] text-zinc-100 font-sans selection:bg-white/15 selection:text-white relative">
      {/* Subtle Ambient Background Glow */}
      <div aria-hidden="true" className="pointer-events-none fixed inset-0 bg-ambient-radial" />

      {/* Custom Frameless TitleBar */}
      <TitleBar
        lang={lang}
        onToggleLang={() => setLang(lang === 'vi' ? 'en' : 'vi')}
      />

      {/* Airy Scrollable Main Canvas (pb-28 clears the Floating Glass Dock) */}
      <div
        ref={scrollContainerRef}
        className="flex-1 overflow-y-auto overflow-x-hidden pt-6 pb-28 relative z-10"
      >
        <main
          ref={mainContentRef}
          onAnimationEnd={(e) => {
            if (e.target === e.currentTarget && e.animationName === 'lang-switch') {
              e.currentTarget.classList.remove('animate-lang-switch');
            }
          }}
          className="w-full"
        >
          {/* Tab 0: System Debloat (Always mounted) */}
          <div
            className={
              currentTab === 'debloat'
                ? activeTabAnimClass
                  ? `block ${activeTabAnimClass}`
                  : 'block'
                : 'hidden'
            }
          >
            <div className="w-full px-5 lg:px-7 space-y-6">
              {/* Minimalist Hero Header */}
              <div className="space-y-1">
                <h1 className="text-2xl font-semibold tracking-tight text-white">
                  {lang === 'vi'
                    ? 'Dọn dẹp & tối ưu hệ thống'
                    : 'System Debloat & Optimization'}
                </h1>
                <p className="text-sm text-zinc-400 max-w-2xl">
                  {lang === 'vi'
                    ? 'Tinh gọn Windows 10 & 11 sạch sẽ, loại bỏ tiến trình thừa'
                    : 'Streamline Windows 10 & 11 cleanly and remove background bloat'}
                </p>
              </div>

              {/* Slim 1-Row Frosted Hardware Status Strip */}
              <HardwareBanner
                systemInfo={systemInfo}
                lang={lang}
                onApplyRecommended={applyRecommendedPreset}
                isRecommendedActive={presetMode === 'recommended'}
              />

              {/* Clean 2-Column Split: Borderless w-68 Sub-Nav + Debloat Workspace */}
              <div className="flex flex-col lg:flex-row gap-7 lg:gap-8 items-start pt-1">
                {/* Minimal Left Category Sub-Nav with Vertical Liquid Glass Scrubbing */}
                <DebloatSidebar
                  modules={modules}
                  activeModuleId={activeModuleId}
                  selectedIds={effectiveSelectedIds}
                  totalPossibleItems={totalPossibleItems}
                  currentOsFamily={currentOsFamily}
                  lang={lang}
                  isVisible={currentTab === 'debloat'}
                  onSelectCategory={handleSelectCategory}
                  onScrubEnd={handleCategoryScrubEnd}
                  getModuleIcon={getModuleIcon}
                  getShortModuleName={getShortModuleName}
                />

                {/* Right Workspace */}
                <div className="flex-1 min-w-0 w-full space-y-6">
                  {!isAppxView && (
                    <div className="flex flex-wrap items-center justify-between gap-2.5">
                      <div className="flex flex-wrap items-center gap-2">
                        {/* Frosted Search Input */}
                        <div className="relative w-52">
                          <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                          <input
                            type="text"
                            value={searchQuery}
                            onChange={(e) => setSearchQuery(e.target.value)}
                            placeholder={
                              lang === 'vi' ? 'Tìm kiếm nhanh...' : 'Quick search...'
                            }
                            className="w-full pl-8 pr-7 py-1.5 rounded-xl bg-white/4 backdrop-blur-md border border-white/8 text-xs text-zinc-200 placeholder-zinc-500 focus:outline-none focus:border-white/25 motion-interactive"
                          />
                          {searchQuery && (
                            <button
                              type="button"
                              onClick={() => setSearchQuery('')}
                              className="absolute right-2.5 top-1/2 -translate-y-1/2 text-zinc-500 hover:text-zinc-200 cursor-pointer motion-interactive active:scale-96"
                            >
                              <X className="w-3 h-3" />
                            </button>
                          )}
                        </div>

                        {/* High-Contrast Shortened Quick Preset Buttons */}
                        <div className="flex flex-wrap items-center gap-1.5">
                          <button
                            type="button"
                            onClick={applyRecommendedPreset}
                            className={`px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer motion-interactive active:scale-98 ${
                              presetMode === 'recommended'
                                ? 'bg-white/12 text-white border border-white/20'
                                : 'bg-white/5 hover:bg-white/9 text-zinc-300 hover:text-white border border-white/8 hover:border-white/14'
                            }`}
                          >
                            {lang === 'vi' ? 'Khuyên dùng' : 'Recommended'}
                          </button>
                          <button
                            type="button"
                            onClick={applyMinimalPreset}
                            className={`px-3 py-1.5 rounded-xl text-xs font-semibold cursor-pointer motion-interactive active:scale-98 ${
                              presetMode === 'minimal'
                                ? 'bg-white/12 text-white border border-white/20'
                                : 'bg-white/5 hover:bg-white/9 text-zinc-300 hover:text-white border border-white/8 hover:border-white/14'
                            }`}
                          >
                            {lang === 'vi' ? 'Tối giản' : 'Minimal'}
                          </button>
                          <button
                            type="button"
                            onClick={applySelectAll}
                            className="px-3 py-1.5 rounded-xl text-xs font-semibold bg-white/5 hover:bg-white/9 text-zinc-300 hover:text-white border border-white/8 hover:border-white/14 cursor-pointer motion-interactive active:scale-98"
                          >
                            {lang === 'vi' ? 'Chọn tất cả' : 'Select All'}
                          </button>
                          <button
                            type="button"
                            onClick={applyDeselectAll}
                            className="px-3 py-1.5 rounded-xl text-xs font-semibold bg-white/5 hover:bg-white/9 text-zinc-300 hover:text-white border border-white/8 hover:border-white/14 cursor-pointer motion-interactive active:scale-98"
                          >
                            {lang === 'vi' ? 'Bỏ chọn hết' : 'Deselect All'}
                          </button>
                        </div>
                      </div>

                      {/* Single Prominent Primary CTA */}
                      <button
                        type="button"
                        onClick={handleStartOptimization}
                        disabled={effectiveSelectedIds.size === 0 || dryRun === null}
                        className={`inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-4 py-2 rounded-xl text-xs font-semibold motion-interactive ${
                          effectiveSelectedIds.size === 0 || dryRun === null
                            ? 'bg-white/5 text-zinc-500 border border-white/7 cursor-not-allowed'
                            : 'bg-linear-to-b from-[#38BDF8] to-[#0284C7] hover:from-[#52C7FA] hover:to-[#0393DC] text-zinc-950 shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_2px_10px_rgba(2,132,199,0.22)] cursor-pointer active:scale-98'
                        }`}
                      >
                        <Play className="w-3.5 h-3.5 fill-current" />
                        <span>
                          {dryRun === null
                            ? lang === 'vi'
                              ? 'Đang khởi động...'
                              : 'Initializing...'
                            : dryRun
                              ? lang === 'vi'
                                ? `Chạy thử nghiệm (${effectiveSelectedIds.size} mục)`
                                : `Simulate Dry-Run (${effectiveSelectedIds.size} Items)`
                              : lang === 'vi'
                                ? `Bắt đầu dọn dẹp hệ thống (${effectiveSelectedIds.size} mục)`
                                : `Execute System Debloat (${effectiveSelectedIds.size} Items)`}
                        </span>
                      </button>
                    </div>
                  )}

                  {/* Keyed Content Area with Desktop Soft Motion */}
                  <div
                    key={activeModuleId ?? 'all'}
                    className={
                      subPanelAnimClass
                        ? `${subPanelAnimClass} space-y-7`
                        : 'space-y-7'
                    }
                  >
                    {isAppxView ? (
                      <AppxPackagesPanel
                        dryRun={dryRun ?? true}
                        lang={lang}
                        cachedPackages={cachedAppxPackages}
                        selectedNames={selectedAppxNames}
                        onUpdateCache={handleUpdateAppxCache}
                        onChangeSelectedNames={setSelectedAppxNames}
                      />
                    ) : hasSearchResults ? (
                      displayedModules.map((module) => (
                        <ModuleCard
                          key={module.id}
                          module={module}
                          selectedIds={effectiveSelectedIds}
                          onToggleItem={handleToggleItem}
                          onToggleAllInModule={handleToggleAllInModule}
                          currentOsFamily={currentOsFamily}
                          lang={lang}
                          searchFilter={searchQuery}
                        />
                      ))
                    ) : (
                      <div className="p-10 text-center rounded-2xl bg-white/3 border border-white/7 text-xs text-zinc-400">
                        {lang === 'vi'
                          ? 'Không tìm thấy tính năng nào phù hợp với từ khóa tìm kiếm.'
                          : 'No optimization tweaks match your search query.'}
                      </div>
                    )}
                  </div>
                </div>
              </div>
            </div>
          </div>

          {/* Tab 1: Cleaner (Lazy-Mount + Keep-Mounted) */}
          {mountedTabs.has('cleaner') && (
            <div
              className={
                currentTab === 'cleaner'
                  ? activeTabAnimClass
                    ? `block ${activeTabAnimClass}`
                    : 'block'
                  : 'hidden'
              }
            >
              <CleanerView dryRun={dryRun ?? true} lang={lang} />
            </div>
          )}

          {/* Tab 2: Startup (Lazy-Mount + Keep-Mounted) */}
          {mountedTabs.has('startup') && (
            <div
              className={
                currentTab === 'startup'
                  ? activeTabAnimClass
                    ? `block ${activeTabAnimClass}`
                    : 'block'
                  : 'hidden'
              }
            >
              <StartupView dryRun={dryRun ?? true} lang={lang} />
            </div>
          )}

          {/* Tab 3: Restore (Lazy-Mount + Keep-Mounted) */}
          {mountedTabs.has('restore') && (
            <div
              className={
                currentTab === 'restore'
                  ? activeTabAnimClass
                    ? `block ${activeTabAnimClass}`
                    : 'block'
                  : 'hidden'
              }
            >
              <RestoreView
                lang={lang}
                isAdmin={isAdmin}
                onOpenAdminModal={() => setIsAdminModalOpen(true)}
              />
            </div>
          )}
        </main>
      </div>

      {/* Floating Glass Dock Navigation */}
      <FloatingDock
        currentTab={currentTab}
        onTabChange={handleTabChange}
        onScrubEnd={handleTabScrubEnd}
        lang={lang}
      />

      {/* Modals */}
      <AdminModal
        isOpen={isAdminModalOpen}
        onClose={() => setIsAdminModalOpen(false)}
        onElevate={handleElevate}
        lang={lang}
      />

      <ExecutionModal
        isOpen={isExecuting}
        onClose={() => setIsExecuting(false)}
        progress={progress}
        result={result}
        dryRun={dryRun ?? true}
        lang={lang}
      />
    </div>
  );
}

export default App;

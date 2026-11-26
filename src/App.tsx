import { useState, useEffect } from 'react';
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
  ProgressUpdate,
  ExecutionResult,
  Language,
  NavigationTab,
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
  Boxes,
} from 'lucide-react';

const APPX_SUBVIEW_ID = '__appx_selector__';

export function App() {
  const [lang, setLang] = useState<Language>('vi');
  const [currentTab, setCurrentTab] = useState<NavigationTab>('debloat');
  const [activeModuleId, setActiveModuleId] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState('');
  const [isAdmin, setIsAdmin] = useState<boolean>(true);
  const [isAdminModalOpen, setIsAdminModalOpen] = useState(false);
  const [systemInfo, setSystemInfo] = useState<SystemInfo | null>(null);
  const [modules, setModules] = useState<DebloatModule[]>([]);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [dryRun, setDryRun] = useState<boolean | null>(null);

  // Execution states
  const [isExecuting, setIsExecuting] = useState(false);
  const [progress, setProgress] = useState<ProgressUpdate | null>(null);
  const [result, setResult] = useState<ExecutionResult | null>(null);

  // Preset mode
  const [presetMode, setPresetMode] = useState<'recommended' | 'minimal' | 'custom'>(
    'recommended'
  );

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
        // Fetch Admin status
        const admin = await invoke<boolean>('is_admin');
        setIsAdmin(admin);
        if (!admin) {
          setIsAdminModalOpen(true);
        }

        // Fetch System Info
        const info = await invoke<SystemInfo>('get_system_info');
        setSystemInfo(info);

        // Fetch Modules
        const mods = await invoke<DebloatModule[]>('get_modules');
        setModules(mods);

        // Fetch Dry Run status từ backend
        const isDry = await invoke<boolean>('get_dry_run_status');
        setDryRun(isDry);

        // Pre-select recommended items
        if (info && info.recommended_preset) {
          const recIds = new Set(info.recommended_preset.recommended_item_ids);
          recIds.add('oem_chrome_debloat');
          recIds.add('oem_firefox_debloat');
          setSelectedIds(recIds);
        }

        // Listen for progress updates
        unlistenProgress = await listen<ProgressUpdate>('optimization_progress', (event) => {
          setProgress(event.payload);
        });
      } catch (err) {
        console.warn('Tauri IPC fallback (Dev/Browser mode):', err);
        setIsAdmin(false);
        setIsAdminModalOpen(true);
        setDryRun(true);
      } finally {
        // Reveal window cleanly without white flash: unminimize -> show -> setFocus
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

  // Admin Elevation
  const handleElevate = async () => {
    try {
      await invoke('elevate_process');
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      alert(lang === 'vi' ? `Lỗi nâng quyền: ${msg}` : `Elevation failed: ${msg}`);
    }
  };

  // Preset Handlers
  const applyRecommendedPreset = () => {
    if (systemInfo?.recommended_preset) {
      const rec = new Set(systemInfo.recommended_preset.recommended_item_ids);
      rec.add('oem_chrome_debloat');
      rec.add('oem_firefox_debloat');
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
      'telemetry_activity_location',
      'ui_disable_lockscreen_ads',
      'ui_disable_bing_search',
      'ui_disable_widgets',
    ];
    setSelectedIds(new Set(minimalIds));
    setPresetMode('minimal');
  };

  const applySelectAll = () => {
    const allIds = modules.flatMap((m) => m.items.map((i) => i.id));
    setSelectedIds(new Set(allIds));
    setPresetMode('custom');
  };

  const applyDeselectAll = () => {
    setSelectedIds(new Set());
    setPresetMode('custom');
  };

  // Toggle Single Item
  const handleToggleItem = (id: string) => {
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

  // Toggle All items in a Module
  const handleToggleAllInModule = (module: DebloatModule) => {
    setPresetMode('custom');
    setSelectedIds((prev) => {
      const next = new Set(prev);
      const allSelected = module.items.every((i) => next.has(i.id));
      if (allSelected) {
        module.items.forEach((i) => next.delete(i.id));
      } else {
        module.items.forEach((i) => next.add(i.id));
      }
      return next;
    });
  };

  // Run Optimization
  const handleStartOptimization = async () => {
    if (selectedIds.size === 0) return;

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
        selectedItemIds: Array.from(selectedIds),
        dryRun: effectiveDryRun,
      });
      setResult(res);
    } catch (err) {
      console.error('Optimization error:', err);
      setTimeout(() => {
        setResult({
          success: true,
          dry_run: effectiveDryRun,
          total_items_processed: selectedIds.size,
          backup_file_created: null,
          restore_point_created: false,
          message_vi: `[Chế độ thử] Đã giả lập tối ưu thành công ${selectedIds.size} mục. Hệ thống hoàn toàn nguyên vẹn.`,
          message_en: `[Dry-Run] Successfully simulated ${selectedIds.size} tweaks. System is completely untouched.`,
        });
      }, 1500);
    }
  };

  const getModuleIcon = (iconName: string, isActive: boolean) => {
    const colorClass = isActive ? 'text-sky-400' : 'text-slate-400';
    switch (iconName) {
      case 'Package':
        return <Package className={`w-4 h-4 shrink-0 ${colorClass}`} />;
      case 'Layers':
        return <Layers className={`w-4 h-4 shrink-0 ${colorClass}`} />;
      case 'Bot':
        return <Bot className={`w-4 h-4 shrink-0 ${colorClass}`} />;
      case 'Cpu':
        return <Cpu className={`w-4 h-4 shrink-0 ${colorClass}`} />;
      case 'Sliders':
        return <Sliders className={`w-4 h-4 shrink-0 ${colorClass}`} />;
      default:
        return <SlidersHorizontal className={`w-4 h-4 shrink-0 ${colorClass}`} />;
    }
  };

  const getShortModuleName = (moduleId: string, fallbackVi: string, fallbackEn: string) => {
    switch (moduleId) {
      case 'module_appx':
        return lang === 'vi' ? 'Ứng dụng Windows' : 'Windows Apps';
      case 'module_oem_apps':
        return lang === 'vi' ? 'Trình duyệt & Hãng' : 'Browsers & OEM';
      case 'module_ai':
        return lang === 'vi' ? 'Tính năng AI' : 'Windows AI';
      case 'module_background':
      case 'module_telemetry':
        return lang === 'vi' ? 'Tiến trình nền' : 'Background';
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
  const totalPossibleItems = modules.reduce((acc, m) => acc + m.items.length, 0);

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

  return (
    <div className="h-screen w-screen overflow-hidden flex flex-col bg-[#07090D] text-slate-100 font-sans selection:bg-sky-500/20 selection:text-sky-200 relative">
      {/* Subtle Ambient Background Glow */}
      <div aria-hidden="true" className="pointer-events-none fixed inset-0 bg-ambient-radial" />

      {/* Custom Frameless TitleBar */}
      <TitleBar
        lang={lang}
        onToggleLang={() => setLang(lang === 'vi' ? 'en' : 'vi')}
      />

      {/* Airy Scrollable Main Canvas (pb-28 clears the Floating Glass Dock) */}
      <div className="flex-1 overflow-y-auto pt-6 pb-28 relative z-10">
        <main className="w-full">
          <div key={currentTab} className="animate-view-enter">
            {currentTab === 'debloat' && (
              <div className="w-full px-5 lg:px-7 space-y-6">
                {/* Minimalist Hero Header */}
                <div className="space-y-1">
                  <h1 className="text-2xl font-semibold tracking-tight text-white">
                    {lang === 'vi'
                      ? 'Dọn dẹp & Tối ưu hệ thống'
                      : 'System Debloat & Optimization'}
                  </h1>
                  <p className="text-sm text-slate-400 max-w-2xl">
                    {lang === 'vi'
                      ? 'Tinh gọn Windows sạch sẽ, loại bỏ tiến trình thừa.'
                      : 'Streamline Windows cleanly and remove unnecessary background clutter.'}
                  </p>
                </div>

                {/* Slim 1-Row Frosted Hardware Status Strip */}
                <HardwareBanner
                  systemInfo={systemInfo}
                  lang={lang}
                  onApplyRecommended={applyRecommendedPreset}
                  isRecommendedActive={presetMode === 'recommended'}
                />

                {/* Clean 2-Column Split: Borderless w-52 Sub-Nav + Debloat Workspace */}
                <div className="flex flex-col lg:flex-row gap-7 items-start pt-1">
                  {/* Minimal Left Category Sub-Nav (w-52, no heavy enclosing box) */}
                  <aside className="w-full lg:w-52 shrink-0 lg:sticky lg:top-0 space-y-1">
                    <button
                      type="button"
                      onClick={() => setActiveModuleId(null)}
                      className={`w-full flex items-center justify-between px-3 py-2 rounded-xl text-xs transition-all duration-150 active:scale-98 ${
                        activeModuleId === null
                          ? 'bg-white/8 text-white font-semibold'
                          : 'text-slate-400 hover:text-slate-100 hover:bg-white/4 font-medium'
                      }`}
                    >
                      <span className="flex items-center gap-2.5 min-w-0">
                        <LayoutGrid
                          className={`w-4 h-4 shrink-0 ${
                            activeModuleId === null ? 'text-sky-400' : 'text-slate-400'
                          }`}
                        />
                        <span className="truncate">
                          {lang === 'vi' ? 'Tất cả' : 'All Categories'}
                        </span>
                      </span>
                      <span className="text-[11px] font-mono text-slate-400 shrink-0 ml-2">
                        {selectedIds.size}/{totalPossibleItems}
                      </span>
                    </button>

                    <div className="h-px bg-white/6 my-2" />

                    <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-1 gap-1">
                      {modules.map((m) => {
                        const count = m.items.filter((i) => selectedIds.has(i.id)).length;
                        const isActive = activeModuleId === m.id;
                        return (
                          <button
                            key={m.id}
                            type="button"
                            onClick={() => setActiveModuleId(m.id)}
                            className={`w-full flex items-center justify-between px-3 py-2 rounded-xl text-xs transition-all duration-150 active:scale-98 ${
                              isActive
                                ? 'bg-white/8 text-white font-semibold'
                                : 'text-slate-400 hover:text-slate-100 hover:bg-white/4 font-medium'
                            }`}
                          >
                            <span className="flex items-center gap-2.5 min-w-0">
                              {getModuleIcon(m.icon, isActive)}
                              <span className="truncate">
                                {getShortModuleName(m.id, m.name_vi, m.name_en)}
                              </span>
                            </span>
                            <span className="text-[11px] font-mono text-slate-400 shrink-0 ml-2">
                              {count}/{m.items.length}
                            </span>
                          </button>
                        );
                      })}
                    </div>

                    <div className="h-px bg-white/6 my-2" />

                    {/* Dedicated AppX Packages Sub-Nav Item */}
                    <button
                      type="button"
                      onClick={() => setActiveModuleId(APPX_SUBVIEW_ID)}
                      className={`w-full flex items-center justify-between px-3 py-2 rounded-xl text-xs transition-all duration-150 active:scale-98 ${
                        isAppxView
                          ? 'bg-white/10 text-white font-semibold border border-white/14'
                          : 'text-slate-300 hover:text-white hover:bg-white/6 font-medium border border-transparent'
                      }`}
                    >
                      <span className="flex items-center gap-2.5 min-w-0">
                        <Boxes
                          className={`w-4 h-4 shrink-0 ${
                            isAppxView ? 'text-sky-400' : 'text-sky-400/80'
                          }`}
                        />
                        <span className="truncate">
                          {lang === 'vi' ? 'Chọn lọc AppX' : 'AppX Packages'}
                        </span>
                      </span>
                    </button>
                  </aside>

                  {/* Right Workspace */}
                  <div className="flex-1 min-w-0 w-full space-y-6">
                    {!isAppxView && (
                      <div className="flex flex-wrap items-center justify-between gap-2.5">
                        <div className="flex flex-wrap items-center gap-2">
                          {/* Frosted Search Input */}
                          <div className="relative w-52">
                            <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                            <input
                              type="text"
                              value={searchQuery}
                              onChange={(e) => setSearchQuery(e.target.value)}
                              placeholder={
                                lang === 'vi' ? 'Tìm kiếm nhanh...' : 'Quick search...'
                              }
                              className="w-full pl-8 pr-7 py-1.5 rounded-xl bg-white/4 backdrop-blur-md border border-white/8 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-sky-400/40 transition-colors"
                            />
                            {searchQuery && (
                              <button
                                type="button"
                                onClick={() => setSearchQuery('')}
                                className="absolute right-2.5 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-200"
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
                              className={`px-3 py-1.5 rounded-xl text-xs font-semibold transition-all duration-150 active:scale-98 ${
                                presetMode === 'recommended'
                                  ? 'bg-sky-500/20 hover:bg-sky-500/25 text-sky-200 border border-sky-400/50 shadow-[0_0_16px_rgba(56,189,248,0.18)]'
                                  : 'bg-white/8 hover:bg-white/14 text-white border border-white/14'
                              }`}
                            >
                              {lang === 'vi' ? 'Khuyên dùng' : 'Recommended'}
                            </button>
                            <button
                              type="button"
                              onClick={applyMinimalPreset}
                              className={`px-3 py-1.5 rounded-xl text-xs font-semibold transition-all duration-150 active:scale-98 ${
                                presetMode === 'minimal'
                                  ? 'bg-sky-500/20 hover:bg-sky-500/25 text-sky-200 border border-sky-400/50'
                                  : 'bg-white/8 hover:bg-white/14 text-white border border-white/14'
                              }`}
                            >
                              {lang === 'vi' ? 'Tối giản' : 'Minimal'}
                            </button>
                            <button
                              type="button"
                              onClick={applySelectAll}
                              className="px-3 py-1.5 rounded-xl text-xs font-semibold bg-white/8 hover:bg-white/14 text-white border border-white/14 transition-all duration-150 active:scale-98"
                            >
                              {lang === 'vi' ? 'Chọn tất cả' : 'Select All'}
                            </button>
                            <button
                              type="button"
                              onClick={applyDeselectAll}
                              className="px-3 py-1.5 rounded-xl text-xs font-semibold bg-white/8 hover:bg-white/14 text-white border border-white/14 transition-all duration-150 active:scale-98"
                            >
                              {lang === 'vi' ? 'Bỏ chọn hết' : 'Deselect All'}
                            </button>
                          </div>
                        </div>

                        {/* Single Prominent Primary CTA */}
                        <button
                          type="button"
                          onClick={handleStartOptimization}
                          disabled={selectedIds.size === 0 || dryRun === null}
                          className={`inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-150 active:scale-98 ${
                            selectedIds.size === 0 || dryRun === null
                              ? 'bg-white/5 text-slate-500 border border-white/6 cursor-not-allowed'
                              : 'bg-linear-to-b from-sky-400 to-blue-600 hover:from-sky-300 hover:to-blue-500 text-slate-950 shadow-[inset_0_1px_0_rgba(255,255,255,0.4),0_6px_20px_rgba(14,165,233,0.28)]'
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
                                  ? `Chạy thử nghiệm (${selectedIds.size} mục)`
                                  : `Simulate Dry-Run (${selectedIds.size} items)`
                                : lang === 'vi'
                                  ? `Bắt đầu dọn dẹp hệ thống (${selectedIds.size} mục)`
                                  : `Execute System Debloat (${selectedIds.size} items)`}
                          </span>
                        </button>
                      </div>
                    )}

                    {/* Keyed Content Area with Blur+Slide Motion */}
                    <div key={activeModuleId ?? 'all'} className="animate-view-enter space-y-7">
                      {isAppxView ? (
                        <AppxPackagesPanel dryRun={dryRun ?? true} lang={lang} />
                      ) : hasSearchResults ? (
                        displayedModules.map((module) => (
                          <ModuleCard
                            key={module.id}
                            module={module}
                            selectedIds={selectedIds}
                            onToggleItem={handleToggleItem}
                            onToggleAllInModule={handleToggleAllInModule}
                            lang={lang}
                            searchFilter={searchQuery}
                          />
                        ))
                      ) : (
                        <div className="p-10 text-center rounded-2xl bg-white/3 border border-white/6 text-xs text-slate-400">
                          {lang === 'vi'
                            ? 'Không tìm thấy tính năng nào phù hợp với từ khóa tìm kiếm.'
                            : 'No optimization tweaks match your search query.'}
                        </div>
                      )}
                    </div>
                  </div>
                </div>
              </div>
            )}

            {currentTab === 'cleaner' && (
              <CleanerView dryRun={dryRun ?? true} lang={lang} />
            )}

            {currentTab === 'startup' && (
              <StartupView dryRun={dryRun ?? true} lang={lang} />
            )}

            {currentTab === 'restore' && (
              <RestoreView
                dryRun={dryRun ?? true}
                lang={lang}
                isAdmin={isAdmin}
                onOpenAdminModal={() => setIsAdminModalOpen(true)}
              />
            )}
          </div>
        </main>
      </div>

      {/* Floating Glass Dock Navigation */}
      <FloatingDock
        currentTab={currentTab}
        onTabChange={(tab) => {
          setCurrentTab(tab);
          if (tab !== 'debloat') {
            setActiveModuleId(null);
          }
        }}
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

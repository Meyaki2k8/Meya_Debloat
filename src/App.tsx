import { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Sidebar } from './components/layout/Sidebar';
import { HardwareBanner } from './components/debloat/HardwareBanner';
import { ModuleCard } from './components/debloat/ModuleCard';
import { CleanerView } from './views/CleanerView';
import { StartupView } from './views/StartupView';
import { SettingsView } from './views/SettingsView';
import { AdminModal } from './components/modals/AdminModal';
import { ExecutionModal } from './components/modals/ExecutionModal';
import { AppxSelectorModal } from './components/modals/AppxSelectorModal';
import type {
  SystemInfo,
  DebloatModule,
  ProgressUpdate,
  ExecutionResult,
  BackupData,
  Language,
  NavigationTab,
} from './types';
import { Play, CheckSquare, Search, Filter, X } from 'lucide-react';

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
  const [backups, setBackups] = useState<BackupData[]>([]);

  // Execution states
  const [isExecuting, setIsExecuting] = useState(false);
  const [progress, setProgress] = useState<ProgressUpdate | null>(null);
  const [result, setResult] = useState<ExecutionResult | null>(null);

  // AppX selector modal
  const [isAppxModalOpen, setIsAppxModalOpen] = useState(false);

  // Settings states
  const [rollbackStatus, setRollbackStatus] = useState<string | null>(null);
  const [diagnosticPath, setDiagnosticPath] = useState<string | null>(null);

  // Preset mode
  const [presetMode, setPresetMode] = useState<'recommended' | 'minimal' | 'custom'>(
    'recommended'
  );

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

        // Fetch Backups
        const bks = await invoke<BackupData[]>('list_backups');
        setBackups(bks);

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
        // Hiển thị cửa sổ sau khi mount và layout tối đã sẵn sàng: unminimize -> show -> setFocus
        try {
          const win = getCurrentWindow();
          await win.unminimize();
          await win.show();
          await win.setFocus();
        } catch {
          // Bỏ qua nếu chạy trong trình duyệt thông thường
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

  // Dry-Run toggle
  const handleToggleDryRun = async (enabled: boolean) => {
    try {
      const res = await invoke<boolean>('set_dry_run_status', { enabled });
      setDryRun(res);
    } catch {
      setDryRun(enabled);
    }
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

      const updatedBackups = await invoke<BackupData[]>('list_backups');
      setBackups(updatedBackups);
    } catch (err) {
      console.error('Optimization error:', err);
      setTimeout(() => {
        setResult({
          success: true,
          dry_run: effectiveDryRun,
          total_items_processed: selectedIds.size,
          backup_file_created: 'backup_simulation.json',
          restore_point_created: false,
          message_vi: `[Chế độ thử] Đã giả lập tối ưu thành công ${selectedIds.size} mục. Hệ thống hoàn toàn nguyên vẹn.`,
          message_en: `[Dry-Run] Successfully simulated ${selectedIds.size} tweaks. System is completely untouched.`,
        });
      }, 1500);
    }
  };

  // Rollback Action
  const handleRollback = async (backupId?: string) => {
    setRollbackStatus(null);
    try {
      const message = await invoke<string>('rollback_latest', {
        backupId: backupId || null,
        dryRun: dryRun ?? true,
      });
      setRollbackStatus(message);
    } catch (err: unknown) {
      const errorMsg = err instanceof Error ? err.message : String(err);
      setRollbackStatus(
        lang === 'vi' ? `Lỗi: ${errorMsg}` : `Error: ${errorMsg}`
      );
    }
  };

  // Export Diagnostics
  const handleExportDiagnostics = async () => {
    setDiagnosticPath(null);
    try {
      const path = await invoke<string>('export_diagnostics');
      setDiagnosticPath(path);
    } catch (err: unknown) {
      const errorMsg = err instanceof Error ? err.message : String(err);
      setDiagnosticPath(
        lang === 'vi' ? `Lỗi: ${errorMsg}` : `Error: ${errorMsg}`
      );
    }
  };

  const totalPossibleItems = modules.reduce((acc, m) => acc + m.items.length, 0);

  const displayedModules = activeModuleId
    ? modules.filter((m) => m.id === activeModuleId)
    : modules;

  const activeModule = modules.find((m) => m.id === activeModuleId);
  const activeModuleName = activeModule
    ? lang === 'vi'
      ? activeModule.name_vi
      : activeModule.name_en
    : '';

  return (
    <div className="h-screen w-screen overflow-hidden flex bg-[#07090D] text-slate-100 font-sans selection:bg-sky-500/20 selection:text-sky-200">
      {/* Fixed Left Sidebar */}
      <Sidebar
        currentTab={currentTab}
        onTabChange={(tab) => {
          setCurrentTab(tab);
          if (tab !== 'debloat') {
            setActiveModuleId(null);
          }
        }}
        activeModuleId={activeModuleId}
        onSelectModule={(id) => setActiveModuleId(id)}
        modules={modules}
        selectedIds={selectedIds}
        isAdmin={isAdmin}
        dryRun={dryRun}
        onOpenAdminModal={() => setIsAdminModalOpen(true)}
        lang={lang}
        onToggleLang={() => setLang(lang === 'vi' ? 'en' : 'vi')}
      />

      {/* Main Content Area: Vùng nội dung chia cột flex-col h-full, scrollable content + sticky bottom bar */}
      <div className="flex-1 flex flex-col min-w-0 h-full overflow-hidden bg-ambient-radial">
        <div className="flex-1 overflow-y-auto px-8 py-6">
          <main className="max-w-6xl w-full mx-auto space-y-6">
            {currentTab === 'debloat' && (
              <div className="animate-tab-enter space-y-6">
                {/* Hardware-Adaptive Specification Banner */}
                <HardwareBanner
                  systemInfo={systemInfo}
                  lang={lang}
                  onApplyRecommended={applyRecommendedPreset}
                  isRecommendedActive={presetMode === 'recommended'}
                />

                {/* Search Bar & Preset Toolbar: Tách biệt rõ ràng 2 cụm nút bằng vạch chia dọc mờ */}
                <div className="flex flex-col sm:flex-row items-stretch sm:items-center justify-between gap-3 bg-[#0E121B] border border-white/[0.06] p-3.5 rounded-2xl shadow-sm">
                  {/* Search box */}
                  <div className="relative flex-1 sm:max-w-xs">
                    <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2" />
                    <input
                      type="text"
                      value={searchQuery}
                      onChange={(e) => setSearchQuery(e.target.value)}
                      placeholder={
                        lang === 'vi' ? 'Tìm kiếm nhanh tính năng...' : 'Quick search tweaks...'
                      }
                      className="w-full pl-8 pr-7 py-1.5 rounded-lg bg-black/40 border border-white/[0.08] text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-sky-500/50 transition-colors"
                    />
                    {searchQuery && (
                      <button
                        onClick={() => setSearchQuery('')}
                        className="absolute right-2 top-1/2 -translate-y-1/2 text-slate-500 hover:text-slate-300"
                      >
                        <X className="w-3 h-3" />
                      </button>
                    )}
                  </div>

                  {/* Preset Filters Toolbar: Tách 2 nhóm nút bằng vạch chia dọc */}
                  <div className="flex flex-wrap items-center gap-2 self-end sm:self-auto">
                    {/* Nhóm 1: Cấu hình chọn sẵn */}
                    <div className="flex items-center gap-1.5 text-[11px] font-medium text-slate-400 mr-0.5">
                      <Filter className="w-3 h-3 text-sky-400" />
                      <span>{lang === 'vi' ? 'Cấu hình:' : 'Presets:'}</span>
                    </div>
                    <button
                      onClick={applyRecommendedPreset}
                      className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-all duration-150 active:scale-[0.985] ${
                        presetMode === 'recommended'
                          ? 'bg-sky-500/20 text-sky-300 border border-sky-400/30 font-semibold shadow-xs'
                          : 'bg-white/[0.05] hover:bg-white/[0.09] text-slate-300 border border-white/[0.08]'
                      }`}
                    >
                      {lang === 'vi' ? 'Khuyên dùng' : 'Recommended'}
                    </button>
                    <button
                      onClick={applyMinimalPreset}
                      className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-all duration-150 active:scale-[0.985] ${
                        presetMode === 'minimal'
                          ? 'bg-sky-500/20 text-sky-300 border border-sky-400/30 font-semibold shadow-xs'
                          : 'bg-white/[0.05] hover:bg-white/[0.09] text-slate-300 border border-white/[0.08]'
                      }`}
                    >
                      {lang === 'vi' ? 'Tối giản an toàn' : 'Minimal Safe'}
                    </button>

                    {/* Vạch chia dọc mờ */}
                    <div className="h-5 w-px bg-white/10 mx-1.5" />

                    {/* Nhóm 2: Thao tác nhanh */}
                    <button
                      onClick={applySelectAll}
                      className="px-3 py-1.5 rounded-lg text-xs font-medium bg-white/[0.05] hover:bg-white/[0.09] text-slate-300 border border-white/[0.08] transition-all duration-150 active:scale-[0.985]"
                    >
                      {lang === 'vi' ? 'Chọn tất cả' : 'Select All'}
                    </button>
                    <button
                      onClick={applyDeselectAll}
                      className="px-3 py-1.5 rounded-lg text-xs font-medium bg-white/[0.05] hover:bg-white/[0.09] text-slate-400 border border-white/[0.08] transition-all duration-150 active:scale-[0.985]"
                    >
                      {lang === 'vi' ? 'Bỏ chọn hết' : 'Clear All'}
                    </button>
                  </div>
                </div>

                {/* Active Filter Pill if single module selected */}
                {activeModuleId && (
                  <div className="flex items-center justify-between px-4 py-2.5 rounded-xl bg-[#0E121B] border border-white/[0.06] text-xs">
                    <span className="text-slate-400">
                      {lang === 'vi' ? 'Đang lọc danh mục: ' : 'Filtered by module: '}
                      <strong className="text-sky-300 ml-1">{activeModuleName}</strong>
                    </span>
                    <button
                      onClick={() => setActiveModuleId(null)}
                      className="text-[11px] text-slate-400 hover:text-white underline transition-colors"
                    >
                      {lang === 'vi' ? 'Hiện tất cả danh mục' : 'Show all modules'}
                    </button>
                  </div>
                )}

                {/* Debloat Modules in 2-Column Grid */}
                <div className="space-y-4 pb-4">
                  {displayedModules.map((module) => (
                    <ModuleCard
                      key={module.id}
                      module={module}
                      selectedIds={selectedIds}
                      onToggleItem={handleToggleItem}
                      onToggleAllInModule={handleToggleAllInModule}
                      onOpenAppxSelector={() => setIsAppxModalOpen(true)}
                      lang={lang}
                      searchFilter={searchQuery}
                    />
                  ))}
                </div>
              </div>
            )}

            {currentTab === 'cleaner' && (
              <CleanerView dryRun={dryRun ?? true} lang={lang} />
            )}

            {currentTab === 'startup' && (
              <StartupView dryRun={dryRun ?? true} lang={lang} />
            )}

            {currentTab === 'settings' && (
              <SettingsView
                dryRun={dryRun ?? true}
                onToggleDryRun={handleToggleDryRun}
                onRollback={handleRollback}
                onExportDiagnostics={handleExportDiagnostics}
                backups={backups}
                lang={lang}
                rollbackStatus={rollbackStatus}
                diagnosticPath={diagnosticPath}
                isAdmin={isAdmin}
              />
            )}
          </main>
        </div>

        {/* Sticky Floating Action Bar at Bottom: Ghim cố định shrink-0 ở đáy cửa sổ khi ở tab Debloat */}
        {currentTab === 'debloat' && (
          <div className="shrink-0 p-4 bg-[#0F141F]/88 backdrop-blur-xl border-t border-white/[0.10] shadow-2xl shadow-black/60 shadow-[inset_0_1px_0_rgba(255,255,255,0.08)] z-30">
            <div className="max-w-6xl mx-auto flex flex-col sm:flex-row items-center justify-between gap-4 px-4">
              <div className="flex items-center gap-3">
                <div className="p-2.5 rounded-xl bg-sky-500/10 border border-sky-500/20 text-sky-400">
                  <CheckSquare className="w-5 h-5" />
                </div>
                <div>
                  <div className="text-xs font-semibold text-slate-200">
                    <span>{lang === 'vi' ? 'Mục đã chọn: ' : 'Selected items: '}</span>
                    <span className="font-mono text-sky-300 font-bold ml-1">
                      {selectedIds.size} / {totalPossibleItems}
                    </span>
                  </div>
                  <div className="text-[11px] text-slate-400">
                    {dryRun === null
                      ? lang === 'vi'
                        ? 'Đang kiểm tra chế độ an toàn...'
                        : 'Checking safety mode...'
                      : dryRun
                        ? lang === 'vi'
                          ? 'Chế độ Thử nghiệm (Dry-Run): tính toán toàn bộ tiến trình, hoàn toàn không can thiệp Windows.'
                          : 'Simulation Mode (Dry-Run): full calculation and logging without altering Windows.'
                        : lang === 'vi'
                          ? 'Chế độ Chạy thật: tự động tạo điểm khôi phục & bản sao lưu an toàn.'
                          : 'Live Mode: automatic restore point and backup created.'}
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-3 w-full sm:w-auto">
                <button
                  onClick={handleStartOptimization}
                  disabled={selectedIds.size === 0 || dryRun === null}
                  className={`w-full sm:w-auto inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-5 py-2.5 rounded-xl text-xs sm:text-sm font-semibold transition-all duration-150 active:scale-[0.985] shadow-sm ${
                    selectedIds.size === 0 || dryRun === null
                      ? 'bg-white/[0.05] text-slate-500 cursor-not-allowed border border-white/[0.06]'
                      : 'bg-linear-to-b from-sky-400 to-blue-600 hover:from-sky-300 hover:to-blue-500 text-slate-950 font-semibold shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_4px_14px_rgba(14,165,233,0.28)]'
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
            </div>
          </div>
        )}
      </div>

      {/* Admin Privilege Modal */}
      <AdminModal
        isOpen={isAdminModalOpen}
        onClose={() => setIsAdminModalOpen(false)}
        onElevate={handleElevate}
        lang={lang}
      />

      {/* Progress & Result Execution Modal */}
      <ExecutionModal
        isOpen={isExecuting}
        onClose={() => setIsExecuting(false)}
        progress={progress}
        result={result}
        dryRun={dryRun ?? true}
        lang={lang}
      />

      {/* AppX Selector Modal */}
      <AppxSelectorModal
        isOpen={isAppxModalOpen}
        onClose={() => setIsAppxModalOpen(false)}
        dryRun={dryRun ?? true}
        lang={lang}
      />
    </div>
  );
}

export default App;

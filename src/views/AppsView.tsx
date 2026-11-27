import React, { useState, useEffect, useMemo, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  Download,
  AppWindow,
  Boxes,
  Check,
  Loader2,
  RefreshCw,
  Search,
  X,
  AlertTriangle,
  CheckCircle2,
  AlertCircle,
  Trash2,
  Info,
} from 'lucide-react';
import { AppxPackagesPanel } from '../components/debloat/AppxPackagesPanel';
import type {
  WingetStatus,
  CatalogApp,
  AppInstallResult,
  InstalledWin32App,
  AppxPackageInfo,
  Language,
} from '../types';

type AppsMode = 'install' | 'win32' | 'appx';

interface AppsViewProps {
  dryRun: boolean;
  lang: Language;
  cachedAppxPackages: AppxPackageInfo[] | null;
  selectedAppxNames: Set<string>;
  onUpdateAppxCache: (packages: AppxPackageInfo[], selectedNames: Set<string>) => void;
  onChangeSelectedAppxNames: (next: Set<string>) => void;
}

const MODE_OPTIONS: Array<{
  id: AppsMode;
  labelVi: string;
  labelEn: string;
  icon: React.ComponentType<{ className?: string }>;
}> = [
  {
    id: 'install',
    labelVi: 'Cài đặt nhanh',
    labelEn: 'Quick Install',
    icon: Download,
  },
  {
    id: 'win32',
    labelVi: 'Xóa ứng dụng',
    labelEn: 'Uninstall Apps',
    icon: AppWindow,
  },
  {
    id: 'appx',
    labelVi: 'Ứng dụng Windows',
    labelEn: 'Windows Apps',
    icon: Boxes,
  },
];

const formatSizeKb = (sizeKb?: number | null): string | null => {
  if (!sizeKb || sizeKb <= 0) return null;
  const mb = sizeKb / 1024;
  if (mb < 1) {
    return `${sizeKb} KB`;
  }
  if (mb < 1024) {
    return `${mb.toFixed(1)} MB`;
  }
  const gb = mb / 1024;
  return `${gb.toFixed(2)} GB`;
};

export const AppsView: React.FC<AppsViewProps> = ({
  dryRun,
  lang,
  cachedAppxPackages,
  selectedAppxNames,
  onUpdateAppxCache,
  onChangeSelectedAppxNames,
}) => {
  const [activeMode, setActiveMode] = useState<AppsMode>('install');

  // Chế độ 1: Cài đặt nhanh qua WinGet
  const [wingetStatus, setWingetStatus] = useState<WingetStatus | null>(null);
  const [catalog, setCatalog] = useState<CatalogApp[]>([]);
  const [isCatalogLoading, setIsCatalogLoading] = useState(true);
  const [selectedCatalogIds, setSelectedCatalogIds] = useState<Set<string>>(new Set());
  const [isInstalling, setIsInstalling] = useState(false);
  const [installError, setInstallError] = useState<string | null>(null);
  const [installResults, setInstallResults] = useState<Record<string, AppInstallResult>>({});

  // Chế độ 2: Phần mềm Win32 đã cài
  const [win32Apps, setWin32Apps] = useState<InstalledWin32App[]>([]);
  const [hasLoadedWin32, setHasLoadedWin32] = useState(false);
  const [isLoadingWin32, setIsLoadingWin32] = useState(false);
  const [win32Search, setWin32Search] = useState('');
  const [showSystemRuntimes, setShowSystemRuntimes] = useState(false);
  const [uninstallingId, setUninstallingId] = useState<string | null>(null);
  const [win32Feedback, setWin32Feedback] = useState<{
    type: 'info' | 'error';
    message: string;
  } | null>(null);

  const loadInstallCatalog = useCallback(async () => {
    setIsCatalogLoading(true);
    setInstallError(null);
    try {
      const [status, apps] = await Promise.all([
        invoke<WingetStatus>('check_winget_available'),
        invoke<CatalogApp[]>('get_app_catalog'),
      ]);
      setWingetStatus(status);
      setCatalog(apps);
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      console.warn('Load app catalog fallback:', msg);
      setWingetStatus({
        available: false,
        version: null,
        message_vi: 'Cần App Installer (WinGet) để tự động cài đặt ứng dụng',
        message_en: 'App Installer (WinGet) is required to install apps automatically',
      });
    } finally {
      setIsCatalogLoading(false);
    }
  }, []);

  useEffect(() => {
    queueMicrotask(() => {
      loadInstallCatalog();
    });
  }, [loadInstallCatalog]);

  const loadWin32Apps = useCallback(async () => {
    setIsLoadingWin32(true);
    setWin32Feedback(null);
    try {
      const list = await invoke<InstalledWin32App[]>('list_installed_win32_apps');
      setWin32Apps(list);
      setHasLoadedWin32(true);
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      console.warn('List Win32 apps fallback:', msg);
      setHasLoadedWin32(true);
      setWin32Feedback({
        type: 'error',
        message:
          lang === 'vi'
            ? `Không thể tải danh sách ứng dụng: ${msg}`
            : `Unable to load installed apps: ${msg}`,
      });
    } finally {
      setIsLoadingWin32(false);
    }
  }, [lang]);

  useEffect(() => {
    if (activeMode !== 'win32' || hasLoadedWin32) return;
    queueMicrotask(() => {
      loadWin32Apps();
    });
  }, [activeMode, hasLoadedWin32, loadWin32Apps]);

  const catalogGroups = useMemo(() => {
    const groups: Array<{
      categoryId: string;
      categoryVi: string;
      categoryEn: string;
      apps: CatalogApp[];
    }> = [];
    const indexByCategory = new Map<string, number>();

    for (const app of catalog) {
      const existingIdx = indexByCategory.get(app.category_id);
      if (existingIdx !== undefined) {
        groups[existingIdx].apps.push(app);
      } else {
        indexByCategory.set(app.category_id, groups.length);
        groups.push({
          categoryId: app.category_id,
          categoryVi: app.category_vi,
          categoryEn: app.category_en,
          apps: [app],
        });
      }
    }

    return groups;
  }, [catalog]);

  const handleToggleCatalogApp = (appId: string) => {
    if (isInstalling) return;
    setSelectedCatalogIds((prev) => {
      const next = new Set(prev);
      if (next.has(appId)) {
        next.delete(appId);
      } else {
        next.add(appId);
      }
      return next;
    });
  };

  const handleClearCatalogSelection = () => {
    if (isInstalling) return;
    setSelectedCatalogIds(new Set());
  };

  const handleInstallSelected = async () => {
    if (selectedCatalogIds.size === 0 || isInstalling || !wingetStatus?.available) {
      return;
    }

    setIsInstalling(true);
    setInstallError(null);

    const orderedIds = catalog
      .filter((app) => selectedCatalogIds.has(app.id))
      .map((app) => app.id);

    try {
      const results = await invoke<AppInstallResult[]>('install_catalog_apps', {
        appIds: orderedIds,
      });

      setInstallResults((prev) => {
        const next = { ...prev };
        for (const item of results) {
          next[item.app_id] = item;
        }
        return next;
      });
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      setInstallError(msg);
    } finally {
      setIsInstalling(false);
    }
  };

  const handleUninstallWin32 = async (app: InstalledWin32App) => {
    if (uninstallingId !== null) return;
    setUninstallingId(app.id);
    setWin32Feedback(null);

    try {
      await invoke<string>('uninstall_win32_app', {
        uninstallString: app.uninstall_string,
      });
      setWin32Feedback({
        type: 'info',
        message:
          lang === 'vi'
            ? `Đã mở trình gỡ cài đặt "${app.name}", nhấn Quét lại sau khi hoàn tất để cập nhật danh sách`
            : `Opened the uninstaller for "${app.name}", click Refresh once done to update the list`,
      });
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      setWin32Feedback({
        type: 'error',
        message:
          lang === 'vi'
            ? `Không thể mở trình gỡ cài đặt cho "${app.name}": ${msg}`
            : `Could not launch uninstaller for "${app.name}": ${msg}`,
      });
    } finally {
      setUninstallingId(null);
    }
  };

  const visibleWin32Apps = useMemo(() => {
    const q = win32Search.trim().toLowerCase();
    return win32Apps.filter((app) => {
      if (!showSystemRuntimes && app.is_system_runtime) {
        return false;
      }
      if (!q) return true;
      return (
        app.name.toLowerCase().includes(q) ||
        (app.publisher?.toLowerCase().includes(q) ?? false)
      );
    });
  }, [win32Apps, win32Search, showSystemRuntimes]);

  const hiddenRuntimeCount = useMemo(
    () => win32Apps.filter((app) => app.is_system_runtime).length,
    [win32Apps]
  );

  const activeModeIndex = MODE_OPTIONS.findIndex((m) => m.id === activeMode);
  const canInstall =
    selectedCatalogIds.size > 0 && !isInstalling && Boolean(wingetStatus?.available);

  return (
    <div className="w-full px-5 lg:px-7 space-y-6">
      {/* Minimalist Hero Header */}
      <div className="space-y-1">
        <h1 className="text-2xl font-semibold tracking-tight text-white">
          {lang === 'vi' ? 'Quản lý ứng dụng' : 'App Manager'}
        </h1>
        <p className="text-sm text-zinc-400 max-w-2xl">
          {lang === 'vi'
            ? 'Cài đặt phần mềm và gỡ bỏ ứng dụng trên máy'
            : 'Install software and remove apps on your PC'}
        </p>
      </div>

      {/* Segmented Control (3 Modes) */}
      <div
        role="tablist"
        aria-label={lang === 'vi' ? 'Chế độ quản lý ứng dụng' : 'App Manager Modes'}
        className="relative inline-grid grid-cols-3 p-1 rounded-xl bg-white/4 border border-white/8 backdrop-blur-md"
      >
        <div
          aria-hidden="true"
          className="segmented-sliding-pill pointer-events-none absolute top-1 bottom-1 left-1 w-[calc((100%-0.5rem)/3)] rounded-lg bg-white/10 border border-white/12 shadow-[inset_0_1px_0_rgba(255,255,255,0.08)]"
          style={{
            transform: `translate3d(${Math.max(0, activeModeIndex) * 100}%, 0, 0)`,
          }}
        />

        {MODE_OPTIONS.map((mode) => {
          const Icon = mode.icon;
          const isActive = activeMode === mode.id;
          return (
            <button
              key={mode.id}
              type="button"
              role="tab"
              aria-selected={isActive}
              onClick={() => setActiveMode(mode.id)}
              className={`relative z-10 inline-flex items-center justify-center gap-2 px-4 py-2 rounded-lg text-xs font-semibold whitespace-nowrap cursor-pointer motion-interactive ${
                isActive ? 'text-white' : 'text-zinc-400 hover:text-zinc-200'
              }`}
            >
              <Icon
                className={`w-3.5 h-3.5 shrink-0 ${isActive ? 'text-sky-400' : 'text-zinc-400'}`}
              />
              <span>{lang === 'vi' ? mode.labelVi : mode.labelEn}</span>
            </button>
          );
        })}
      </div>

      {/* Mode Content Area */}
      <div key={activeMode} className="animate-panel-slide-up">
        {activeMode === 'install' && (
          <div className="space-y-5">
            {/* WinGet Unavailable Notice */}
            {wingetStatus && !wingetStatus.available && (
              <div className="p-3.5 rounded-xl bg-amber-500/8 border border-amber-500/20 text-amber-200 text-xs flex flex-col sm:flex-row sm:items-center justify-between gap-3">
                <div className="flex items-start gap-2.5">
                  <AlertTriangle className="w-4 h-4 shrink-0 text-amber-400 mt-0.5" />
                  <span>
                    {lang === 'vi'
                      ? 'Máy cần có App Installer (WinGet) từ Microsoft Store để cài đặt tự động'
                      : 'App Installer (WinGet) from Microsoft Store is required for automatic installation'}
                  </span>
                </div>
                <button
                  type="button"
                  onClick={loadInstallCatalog}
                  disabled={isCatalogLoading || isInstalling}
                  className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium bg-amber-500/15 hover:bg-amber-500/25 text-amber-100 border border-amber-500/25 cursor-pointer motion-interactive shrink-0 disabled:opacity-50"
                >
                  <RefreshCw
                    className={`w-3.5 h-3.5 ${isCatalogLoading ? 'animate-spin' : ''}`}
                  />
                  <span>{lang === 'vi' ? 'Kiểm tra lại' : 'Recheck'}</span>
                </button>
              </div>
            )}

            {/* Action Bar */}
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex flex-wrap items-center gap-2.5">
                <span className="text-xs font-medium text-zinc-300">
                  {lang === 'vi'
                    ? `Đã chọn ${selectedCatalogIds.size}/${catalog.length} ứng dụng`
                    : `Selected ${selectedCatalogIds.size}/${catalog.length} apps`}
                </span>
                <button
                  type="button"
                  onClick={handleClearCatalogSelection}
                  disabled={selectedCatalogIds.size === 0 || isInstalling}
                  className="px-3 py-1.5 rounded-xl text-xs font-medium bg-white/5 hover:bg-white/9 text-zinc-300 hover:text-white border border-white/8 hover:border-white/14 cursor-pointer motion-interactive active:scale-98 disabled:opacity-40 disabled:cursor-not-allowed disabled:active:scale-100"
                >
                  {lang === 'vi' ? 'Bỏ chọn' : 'Clear'}
                </button>
              </div>

              <button
                type="button"
                onClick={handleInstallSelected}
                disabled={!canInstall}
                className={`inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-4 py-2 rounded-xl text-xs font-semibold motion-interactive ${
                  !canInstall
                    ? 'bg-white/5 text-zinc-500 border border-white/7 cursor-not-allowed'
                    : 'bg-linear-to-b from-[#38BDF8] to-[#0284C7] hover:from-[#52C7FA] hover:to-[#0393DC] text-zinc-950 shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_2px_10px_rgba(2,132,199,0.22)] cursor-pointer active:scale-98'
                }`}
              >
                {isInstalling ? (
                  <>
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                    <span>
                      {lang === 'vi'
                        ? `Đang cài đặt (${selectedCatalogIds.size})`
                        : `Installing (${selectedCatalogIds.size})`}
                    </span>
                  </>
                ) : (
                  <>
                    <Download className="w-3.5 h-3.5" />
                    <span>
                      {lang === 'vi'
                        ? `Cài đặt đã chọn (${selectedCatalogIds.size})`
                        : `Install Selected (${selectedCatalogIds.size})`}
                    </span>
                  </>
                )}
              </button>
            </div>

            {/* Active Installation Status Strip */}
            {isInstalling && (
              <div className="p-3.5 rounded-xl bg-sky-500/8 border border-sky-500/20 text-sky-200 text-xs flex items-center gap-2.5 animate-panel-slide-up">
                <Loader2 className="w-4 h-4 shrink-0 text-sky-400 animate-spin" />
                <span>
                  {lang === 'vi'
                    ? 'Đang tải và cài đặt lần lượt, vui lòng giữ ứng dụng mở'
                    : 'Downloading and installing sequentially, please keep the app open'}
                </span>
              </div>
            )}

            {/* Global Install Error */}
            {installError && (
              <div className="p-3.5 rounded-xl bg-rose-500/8 border border-rose-500/20 text-rose-300 text-xs flex items-center gap-2.5 animate-panel-slide-up">
                <AlertCircle className="w-4 h-4 shrink-0 text-rose-400" />
                <span>{installError}</span>
              </div>
            )}

            {/* 4 Catalog Groups */}
            {isCatalogLoading ? (
              <div className="py-16 flex flex-col items-center justify-center gap-3 text-zinc-400 rounded-2xl bg-white/3 border border-white/7">
                <Loader2 className="w-6 h-6 text-zinc-300 animate-spin" />
                <span className="text-xs">
                  {lang === 'vi'
                    ? 'Đang tải danh sách ứng dụng'
                    : 'Loading application catalog'}
                </span>
              </div>
            ) : catalogGroups.length === 0 ? (
              <div className="py-14 text-center rounded-2xl bg-white/3 border border-white/7 text-xs text-zinc-400">
                {lang === 'vi'
                  ? 'Chưa thể tải danh sách ứng dụng'
                  : 'Unable to load the application catalog'}
              </div>
            ) : (
              <div className="space-y-6">
                {catalogGroups.map((group) => (
                  <section key={group.categoryId} className="space-y-3">
                    <div className="flex items-center justify-between border-b border-white/7 pb-2">
                      <h2 className="text-xs font-semibold uppercase tracking-wider text-zinc-300">
                        {lang === 'vi' ? group.categoryVi : group.categoryEn}
                      </h2>
                      <span className="text-[11px] font-mono text-zinc-500">
                        {group.apps.length}
                      </span>
                    </div>

                    <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
                      {group.apps.map((app) => {
                        const isSelected = selectedCatalogIds.has(app.id);
                        const result = installResults[app.id];
                        const appName = lang === 'vi' ? app.name_vi : app.name_en;
                        const appDesc =
                          lang === 'vi' ? app.description_vi : app.description_en;

                        return (
                          <div
                            key={app.id}
                            onClick={() => handleToggleCatalogApp(app.id)}
                            className={`group p-4 rounded-xl border motion-interactive flex flex-col justify-between gap-2.5 select-none ${
                              isInstalling
                                ? isSelected
                                  ? 'border-sky-500/35 bg-sky-500/5 opacity-85 cursor-not-allowed'
                                  : 'bg-white/3 border-white/7 opacity-55 cursor-not-allowed'
                                : isSelected
                                  ? 'border-sky-500/35 bg-sky-500/5 hover:bg-sky-500/8 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)] cursor-pointer active:scale-98'
                                  : 'bg-white/3 hover:bg-white/5 border-white/7 hover:border-white/14 shadow-[inset_0_1px_0_rgba(255,255,255,0.03)] cursor-pointer active:scale-98'
                            }`}
                          >
                            <div className="flex items-start justify-between gap-3">
                              <div className="min-w-0 space-y-1">
                                <div
                                  className="text-[13.5px] font-semibold text-zinc-100 leading-snug truncate"
                                  title={appName}
                                >
                                  {appName}
                                </div>
                                <p
                                  className="text-xs text-zinc-400 truncate"
                                  title={appDesc}
                                >
                                  {appDesc}
                                </p>
                              </div>

                              {/* Checkbox UI */}
                              <button
                                type="button"
                                role="checkbox"
                                aria-checked={isSelected}
                                aria-label={appName}
                                disabled={isInstalling}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  handleToggleCatalogApp(app.id);
                                }}
                                className={`w-5 h-5 rounded-md border flex items-center justify-center shrink-0 mt-0.5 motion-interactive ${
                                  isInstalling ? 'cursor-not-allowed' : 'cursor-pointer'
                                } ${
                                  isSelected
                                    ? 'bg-sky-500 border-sky-400 text-white shadow-[0_0_10px_rgba(14,165,233,0.25)]'
                                    : 'border-white/20 bg-white/4 hover:border-white/35 group-hover:border-white/35'
                                }`}
                              >
                                {isSelected && (
                                  <Check className="w-3.5 h-3.5 stroke-[2.5] text-white" />
                                )}
                              </button>
                            </div>

                            {result && (
                              <div className="pt-2 border-t border-white/6 space-y-1">
                                <div className="flex items-center gap-1.5">
                                  {result.status === 'installed' && (
                                    <span className="inline-flex items-center gap-1 text-[11px] font-medium px-2 py-0.5 rounded-md bg-emerald-500/12 text-emerald-300 border border-emerald-500/20">
                                      <CheckCircle2 className="w-3 h-3 text-emerald-400" />
                                      <span>
                                        {lang === 'vi' ? 'Đã cài' : 'Installed'}
                                      </span>
                                    </span>
                                  )}
                                  {result.status === 'already_installed' && (
                                    <span className="inline-flex items-center gap-1 text-[11px] font-medium px-2 py-0.5 rounded-md bg-sky-500/10 text-sky-300 border border-sky-500/20">
                                      <Info className="w-3 h-3 text-sky-400" />
                                      <span>
                                        {lang === 'vi' ? 'Đã có sẵn' : 'Already Installed'}
                                      </span>
                                    </span>
                                  )}
                                  {result.status === 'failed' && (
                                    <span className="inline-flex items-center gap-1 text-[11px] font-medium px-2 py-0.5 rounded-md bg-rose-500/12 text-rose-300 border border-rose-500/20">
                                      <AlertCircle className="w-3 h-3 text-rose-400" />
                                      <span>
                                        {lang === 'vi' ? 'Thất bại' : 'Failed'}
                                      </span>
                                    </span>
                                  )}
                                </div>
                                {result.status === 'failed' && (
                                  <p
                                    className="text-[11px] text-rose-300/90 line-clamp-2"
                                    title={
                                      lang === 'vi' ? result.message_vi : result.message_en
                                    }
                                  >
                                    {lang === 'vi' ? result.message_vi : result.message_en}
                                  </p>
                                )}
                              </div>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  </section>
                ))}
              </div>
            )}
          </div>
        )}

        {activeMode === 'win32' && (
          <div className="space-y-5">
            {/* Toolbar: Search + Count + System Runtime Filter + Refresh */}
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div className="flex flex-wrap items-center gap-3">
                <div className="relative w-64">
                  <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                  <input
                    type="text"
                    value={win32Search}
                    onChange={(e) => setWin32Search(e.target.value)}
                    placeholder={
                      lang === 'vi'
                        ? 'Tìm theo tên hoặc nhà phát hành...'
                        : 'Search by name or publisher...'
                    }
                    className="w-full pl-8 pr-7 py-1.5 rounded-xl bg-white/4 backdrop-blur-md border border-white/8 text-xs text-zinc-200 placeholder-zinc-500 focus:outline-none focus:border-white/25 motion-interactive"
                  />
                  {win32Search && (
                    <button
                      type="button"
                      onClick={() => setWin32Search('')}
                      aria-label={lang === 'vi' ? 'Xóa tìm kiếm' : 'Clear search'}
                      className="absolute right-2.5 top-1/2 -translate-y-1/2 text-zinc-500 hover:text-zinc-200 cursor-pointer motion-interactive"
                    >
                      <X className="w-3 h-3" />
                    </button>
                  )}
                </div>

                <span className="text-[11px] px-2 py-1 rounded-lg bg-white/5 text-zinc-300 font-mono border border-white/8">
                  {lang === 'vi'
                    ? `${visibleWin32Apps.length} phần mềm`
                    : `${visibleWin32Apps.length} apps`}
                </span>

                <button
                  type="button"
                  role="checkbox"
                  aria-checked={showSystemRuntimes}
                  onClick={() => setShowSystemRuntimes((prev) => !prev)}
                  className="inline-flex items-center gap-2 px-3 py-1.5 rounded-xl text-xs font-medium bg-white/4 hover:bg-white/7 text-zinc-300 hover:text-white border border-white/8 cursor-pointer motion-interactive select-none"
                >
                  <span
                    className={`w-4 h-4 rounded border flex items-center justify-center motion-interactive ${
                      showSystemRuntimes
                        ? 'bg-sky-500 border-sky-400 text-white'
                        : 'border-white/20 bg-white/4'
                    }`}
                  >
                    {showSystemRuntimes && <Check className="w-3 h-3 stroke-[2.5]" />}
                  </span>
                  <span>
                    {lang === 'vi'
                      ? `Hiện thành phần hệ thống (${hiddenRuntimeCount})`
                      : `Show System Runtimes (${hiddenRuntimeCount})`}
                  </span>
                </button>
              </div>

              <button
                type="button"
                onClick={loadWin32Apps}
                disabled={isLoadingWin32 || uninstallingId !== null}
                className="inline-flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium bg-white/5 hover:bg-white/9 text-zinc-200 hover:text-white border border-white/8 hover:border-white/14 cursor-pointer motion-interactive active:scale-98 shrink-0 disabled:opacity-50 disabled:cursor-not-allowed disabled:active:scale-100"
              >
                <RefreshCw
                  className={`w-3.5 h-3.5 text-zinc-400 ${
                    isLoadingWin32 ? 'animate-spin text-white' : ''
                  }`}
                />
                <span>{lang === 'vi' ? 'Quét lại' : 'Refresh'}</span>
              </button>
            </div>

            {/* Feedback Banner */}
            {win32Feedback && (
              <div
                className={`p-3.5 rounded-xl border text-xs flex items-center gap-2.5 animate-panel-slide-up ${
                  win32Feedback.type === 'error'
                    ? 'bg-rose-500/8 border-rose-500/20 text-rose-300'
                    : 'bg-sky-500/8 border-sky-500/20 text-sky-200'
                }`}
              >
                {win32Feedback.type === 'error' ? (
                  <AlertCircle className="w-4 h-4 shrink-0 text-rose-400" />
                ) : (
                  <Info className="w-4 h-4 shrink-0 text-sky-400" />
                )}
                <span>{win32Feedback.message}</span>
              </div>
            )}

            {/* Win32 App List */}
            {isLoadingWin32 ? (
              <div className="py-16 flex flex-col items-center justify-center gap-3 text-zinc-400 rounded-2xl bg-white/3 border border-white/7">
                <Loader2 className="w-6 h-6 text-zinc-300 animate-spin" />
                <span className="text-xs">
                  {lang === 'vi'
                    ? 'Đang tìm các ứng dụng đã cài trên máy'
                    : 'Scanning installed applications on this PC'}
                </span>
              </div>
            ) : visibleWin32Apps.length === 0 ? (
              <div className="py-14 text-center rounded-2xl bg-white/3 border border-white/7 text-xs text-zinc-400">
                {lang === 'vi'
                  ? 'Không tìm thấy ứng dụng phù hợp'
                  : 'No matching applications found'}
              </div>
            ) : (
              <div className="space-y-2.5">
                {visibleWin32Apps.map((app) => {
                  const formattedSize = formatSizeKb(app.estimated_size_kb);
                  const isRowUninstalling = uninstallingId === app.id;
                  const metaParts = [
                    app.publisher,
                    app.version ? `v${app.version}` : null,
                    app.install_date,
                    formattedSize,
                  ].filter((part): part is string => Boolean(part));

                  return (
                    <div
                      key={app.id}
                      className="p-4 rounded-xl bg-white/3 hover:bg-white/5 border border-white/7 hover:border-white/12 shadow-[inset_0_1px_0_rgba(255,255,255,0.03)] flex flex-col sm:flex-row sm:items-center justify-between gap-3 motion-interactive"
                    >
                      <div className="min-w-0 space-y-1">
                        <div className="flex flex-wrap items-center gap-2 min-w-0">
                          <span className="text-[13.5px] font-semibold text-zinc-100 truncate">
                            {app.name}
                          </span>
                          {app.is_system_runtime && (
                            <span className="text-[10px] font-medium px-1.5 py-0.5 rounded bg-amber-500/12 text-amber-300 border border-amber-500/20 shrink-0">
                              {lang === 'vi' ? 'Thành phần hệ thống' : 'System Runtime'}
                            </span>
                          )}
                        </div>

                        {metaParts.length > 0 && (
                          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-zinc-400">
                            {metaParts.map((part, idx) => (
                              <span key={`${app.id}-meta-${idx}`} className="truncate max-w-xs">
                                {part}
                              </span>
                            ))}
                          </div>
                        )}
                      </div>

                      <button
                        type="button"
                        onClick={() => handleUninstallWin32(app)}
                        disabled={uninstallingId !== null}
                        className="inline-flex items-center justify-center gap-1.5 px-3.5 py-1.5 rounded-xl text-xs font-medium bg-white/5 hover:bg-rose-500/15 text-zinc-200 hover:text-rose-200 border border-white/8 hover:border-rose-500/30 cursor-pointer motion-interactive active:scale-98 shrink-0 disabled:opacity-50 disabled:cursor-not-allowed disabled:active:scale-100"
                      >
                        {isRowUninstalling ? (
                          <Loader2 className="w-3.5 h-3.5 animate-spin" />
                        ) : (
                          <Trash2 className="w-3.5 h-3.5" />
                        )}
                        <span>{lang === 'vi' ? 'Gỡ cài đặt' : 'Uninstall'}</span>
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}

        {activeMode === 'appx' && (
          <AppxPackagesPanel
            embedded
            dryRun={dryRun}
            lang={lang}
            cachedPackages={cachedAppxPackages}
            selectedNames={selectedAppxNames}
            onUpdateCache={onUpdateAppxCache}
            onChangeSelectedNames={onChangeSelectedAppxNames}
          />
        )}
      </div>
    </div>
  );
};

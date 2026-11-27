import React, { useState, useEffect, useMemo, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  Search,
  Package,
  ShieldCheck,
  Trash2,
  Loader2,
  AlertCircle,
  Sparkles,
  RefreshCw,
  Check,
} from 'lucide-react';
import type { AppxPackageInfo, Language } from '../../types';

interface AppxPackagesPanelProps {
  dryRun: boolean;
  lang: Language;
  cachedPackages: AppxPackageInfo[] | null;
  selectedNames: Set<string>;
  onUpdateCache: (packages: AppxPackageInfo[], selectedNames: Set<string>) => void;
  onChangeSelectedNames: (next: Set<string>) => void;
  embedded?: boolean;
}

const BROWSER_MOCK_PACKAGES: AppxPackageInfo[] = [
  {
    name: 'Microsoft.BingNews',
    display_name: 'Tin tức & báo chí (Bing News)',
    package_full_name: 'Microsoft.BingNews_4.54.52002.0_x64__8wekyb3d8bbwe',
    is_removable: true,
    is_recommended: true,
  },
  {
    name: 'Microsoft.BingWeather',
    display_name: 'Thời tiết (Bing Weather)',
    package_full_name: 'Microsoft.BingWeather_4.54.52002.0_x64__8wekyb3d8bbwe',
    is_removable: true,
    is_recommended: true,
  },
  {
    name: 'Clipchamp.Clipchamp',
    display_name: 'Trình chỉnh sửa video Clipchamp',
    package_full_name: 'Clipchamp.Clipchamp_3.1.10.0_neutral__yxz26nhyzhsrt',
    is_removable: true,
    is_recommended: true,
  },
  {
    name: 'Microsoft.MicrosoftSolitaireCollection',
    display_name: 'Bộ bài Solitaire Collection',
    package_full_name: 'Microsoft.MicrosoftSolitaireCollection_4.19.3051.0_x64__8wekyb3d8bbwe',
    is_removable: true,
    is_recommended: true,
  },
  {
    name: 'Microsoft.WindowsFeedbackHub',
    display_name: 'Trung tâm phản hồi (Feedback Hub)',
    package_full_name: 'Microsoft.WindowsFeedbackHub_1.2407.2272.0_x64__8wekyb3d8bbwe',
    is_removable: true,
    is_recommended: true,
  },
  {
    name: 'Microsoft.OutlookForWindows',
    display_name: 'Microsoft Outlook (bản mới)',
    package_full_name: 'Microsoft.OutlookForWindows_1.2024.1107.100_x64__8wekyb3d8bbwe',
    is_removable: true,
    is_recommended: false,
  },
  {
    name: 'Microsoft.YourPhone',
    display_name: 'Liên kết điện thoại (Phone Link)',
    package_full_name: 'Microsoft.YourPhone_1.24092.122.0_x64__8wekyb3d8bbwe',
    is_removable: true,
    is_recommended: false,
  },
];

export const AppxPackagesPanel: React.FC<AppxPackagesPanelProps> = ({
  dryRun,
  lang,
  cachedPackages,
  selectedNames,
  onUpdateCache,
  onChangeSelectedNames,
  embedded = false,
}) => {
  const [loading, setLoading] = useState(cachedPackages === null);
  const [error, setError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState('');
  const [isRemoving, setIsRemoving] = useState(false);
  const [removalResult, setRemovalResult] = useState<string | null>(null);

  const packages = useMemo(() => cachedPackages ?? [], [cachedPackages]);

  const scanPackages = useCallback(async () => {
    setLoading(true);
    setError(null);
    setRemovalResult(null);
    try {
      const res = await invoke<AppxPackageInfo[]>('scan_installed_appx');
      const recommended = new Set(
        res.filter((p) => p.is_recommended).map((p) => p.name)
      );
      onUpdateCache(res, recommended);
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      console.warn('Scan AppX fallback (browser preview):', msg);
      const recommended = new Set(
        BROWSER_MOCK_PACKAGES.filter((p) => p.is_recommended).map((p) => p.name)
      );
      onUpdateCache(BROWSER_MOCK_PACKAGES, recommended);
    } finally {
      setLoading(false);
    }
  }, [onUpdateCache]);

  // Only auto-scan on the first open when session cache is empty
  useEffect(() => {
    if (cachedPackages !== null) return;
    queueMicrotask(() => {
      scanPackages();
    });
  }, [cachedPackages, scanPackages]);

  const filteredPackages = useMemo(() => {
    if (!searchQuery.trim()) return packages;
    const q = searchQuery.toLowerCase();
    return packages.filter(
      (p) =>
        p.display_name.toLowerCase().includes(q) ||
        p.name.toLowerCase().includes(q)
    );
  }, [packages, searchQuery]);

  const handleToggle = (name: string) => {
    const next = new Set(selectedNames);
    if (next.has(name)) {
      next.delete(name);
    } else {
      next.add(name);
    }
    onChangeSelectedNames(next);
  };

  const handleSelectRecommended = () => {
    const recommended = packages.filter((p) => p.is_recommended).map((p) => p.name);
    onChangeSelectedNames(new Set(recommended));
  };

  const handleSelectAll = () => {
    onChangeSelectedNames(new Set(filteredPackages.map((p) => p.name)));
  };

  const handleDeselectAll = () => {
    onChangeSelectedNames(new Set());
  };

  const handleExecuteRemoval = async () => {
    if (selectedNames.size === 0) return;
    setIsRemoving(true);
    setError(null);
    setRemovalResult(null);

    const namesToRemove = Array.from(selectedNames);

    try {
      const count = await invoke<number>('remove_custom_appx', {
        packageNames: namesToRemove,
        dryRun,
      });

      setRemovalResult(
        dryRun
          ? lang === 'vi'
            ? `[Thử nghiệm] Đã mô phỏng gỡ bỏ thành công ${count} ứng dụng cài sẵn. Hệ thống hoàn toàn nguyên vẹn.`
            : `[Dry-Run] Simulated removal of ${count} pre-installed apps. Your system is completely untouched.`
          : lang === 'vi'
            ? `Đã gỡ bỏ thành công ${count} ứng dụng cài sẵn đã chọn.`
            : `Successfully uninstalled ${count} selected pre-installed apps.`
      );

      if (!dryRun) {
        try {
          const fresh = await invoke<AppxPackageInfo[]>('scan_installed_appx');
          onUpdateCache(fresh, new Set());
        } catch {
          const remaining = packages.filter((p) => !selectedNames.has(p.name));
          onUpdateCache(remaining, new Set());
        }
      }
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      setError(msg);
    } finally {
      setIsRemoving(false);
    }
  };

  return (
    <div className="space-y-5">
      {/* Section Header */}
      {embedded ? (
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pb-2.5 border-b border-white/7">
          <div className="flex items-center gap-2.5 min-w-0">
            <p className="text-xs text-zinc-400">
              {lang === 'vi'
                ? 'Chọn và gỡ bỏ riêng lẻ các ứng dụng cài sẵn không cần thiết trên Windows'
                : 'Select and remove unwanted pre-installed Windows apps'}
            </p>
            <span className="text-[11px] px-1.5 py-0.5 rounded-md bg-white/5 text-zinc-300 font-mono border border-white/8 shrink-0">
              {selectedNames.size}/{packages.length}
            </span>
          </div>

          <button
            type="button"
            onClick={() => scanPackages()}
            disabled={loading || isRemoving}
            className="inline-flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium bg-white/5 hover:bg-white/9 text-zinc-200 hover:text-white border border-white/8 hover:border-white/14 cursor-pointer motion-interactive active:scale-98 shrink-0 disabled:opacity-50 disabled:cursor-not-allowed disabled:active:scale-100"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 text-zinc-400 ${loading ? 'animate-spin text-white' : ''}`}
            />
            <span>{lang === 'vi' ? 'Quét lại' : 'Rescan'}</span>
          </button>
        </div>
      ) : (
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pb-2.5 border-b border-white/7">
          <div className="flex items-center gap-3 min-w-0">
            <div className="w-8 h-8 rounded-lg bg-white/4 border border-white/8 flex items-center justify-center shrink-0 text-zinc-400">
              <Package className="w-4 h-4" />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <h2 className="text-sm font-semibold text-white tracking-tight">
                  {lang === 'vi' ? 'Gỡ ứng dụng cài sẵn' : 'Pre-installed Apps'}
                </h2>
                <span className="text-[11px] px-1.5 py-0.5 rounded-md bg-white/5 text-zinc-300 font-mono border border-white/8">
                  {selectedNames.size}/{packages.length}
                </span>
              </div>
              <p className="text-xs text-zinc-400 mt-0.5 line-clamp-1">
                {lang === 'vi'
                  ? 'Chọn và gỡ bỏ riêng lẻ các ứng dụng cài sẵn không cần thiết'
                  : 'Select and remove unwanted pre-installed Windows apps'}
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={() => scanPackages()}
            disabled={loading || isRemoving}
            className="inline-flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium bg-white/5 hover:bg-white/9 text-zinc-200 hover:text-white border border-white/8 hover:border-white/14 cursor-pointer motion-interactive active:scale-98 shrink-0 disabled:opacity-50 disabled:cursor-not-allowed disabled:active:scale-100"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 text-zinc-400 ${loading ? 'animate-spin text-white' : ''}`}
            />
            <span>{lang === 'vi' ? 'Quét lại' : 'Rescan'}</span>
          </button>
        </div>
      )}

      {/* Toolbar: Search + Quick Selection + Primary Uninstall Action */}
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative w-56">
            <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={lang === 'vi' ? 'Tìm ứng dụng...' : 'Search apps...'}
              className="w-full pl-8 pr-3 py-1.5 rounded-xl bg-white/4 backdrop-blur-md border border-white/8 text-xs text-zinc-200 placeholder-zinc-500 focus:outline-none focus:border-white/25 motion-interactive"
            />
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              onClick={handleSelectRecommended}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium bg-white/7 hover:bg-white/11 text-zinc-100 border border-white/12 cursor-pointer motion-interactive active:scale-98"
            >
              <Sparkles className="w-3.5 h-3.5 text-zinc-400" />
              <span>{lang === 'vi' ? 'Khuyên gỡ' : 'Recommended'}</span>
            </button>
            <button
              type="button"
              onClick={handleSelectAll}
              className="px-3 py-1.5 rounded-xl text-xs font-medium bg-white/5 hover:bg-white/9 text-zinc-200 hover:text-white border border-white/8 hover:border-white/14 cursor-pointer motion-interactive active:scale-98"
            >
              {lang === 'vi' ? 'Chọn tất cả' : 'Select All'}
            </button>
            <button
              type="button"
              onClick={handleDeselectAll}
              className="px-3 py-1.5 rounded-xl text-xs font-medium bg-white/5 hover:bg-white/9 text-zinc-200 hover:text-white border border-white/8 hover:border-white/14 cursor-pointer motion-interactive active:scale-98"
            >
              {lang === 'vi' ? 'Bỏ chọn hết' : 'Deselect All'}
            </button>
          </div>
        </div>

        <button
          type="button"
          onClick={handleExecuteRemoval}
          disabled={selectedNames.size === 0 || isRemoving || loading}
          className={`inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-4 py-2 rounded-xl text-xs font-semibold motion-interactive ${
            selectedNames.size === 0 || isRemoving || loading
              ? 'bg-white/5 text-zinc-500 border border-white/7 cursor-not-allowed'
              : 'bg-linear-to-b from-[#38BDF8] to-[#0284C7] hover:from-[#52C7FA] hover:to-[#0393DC] text-zinc-950 shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_2px_10px_rgba(2,132,199,0.22)] cursor-pointer active:scale-98'
          }`}
        >
          {isRemoving ? (
            <>
              <Loader2 className="w-3.5 h-3.5 animate-spin" />
              <span>{lang === 'vi' ? 'Đang gỡ bỏ...' : 'Uninstalling...'}</span>
            </>
          ) : (
            <>
              <Trash2 className="w-3.5 h-3.5" />
              <span>
                {lang === 'vi'
                  ? `Gỡ ứng dụng đã chọn (${selectedNames.size})`
                  : `Uninstall Selected (${selectedNames.size})`}
              </span>
            </>
          )}
        </button>
      </div>

      {/* Feedback Banners */}
      {removalResult && (
        <div className="p-3.5 rounded-xl bg-emerald-500/8 border border-emerald-500/20 text-emerald-300 text-xs flex items-center gap-2 animate-panel-slide-up">
          <ShieldCheck className="w-4 h-4 shrink-0 text-emerald-400" />
          <span>{removalResult}</span>
        </div>
      )}

      {error && (
        <div className="p-3.5 rounded-xl bg-rose-500/8 border border-rose-500/20 text-rose-300 text-xs flex items-center gap-2 animate-panel-slide-up">
          <AlertCircle className="w-4 h-4 shrink-0 text-rose-400" />
          <span>{error}</span>
        </div>
      )}

      {/* Full-Fluid Grid of Pre-installed Apps */}
      {loading ? (
        <div className="py-16 flex flex-col items-center justify-center gap-3 text-zinc-400 rounded-2xl bg-white/3 border border-white/7">
          <Loader2 className="w-6 h-6 text-zinc-300 animate-spin" />
          <span className="text-xs">
            {lang === 'vi'
              ? 'Đang quét danh sách ứng dụng cài sẵn trên máy...'
              : 'Scanning installed apps on this PC...'}
          </span>
        </div>
      ) : filteredPackages.length === 0 ? (
        <div className="py-14 text-center rounded-2xl bg-white/3 border border-white/7 text-xs text-zinc-400">
          {lang === 'vi'
            ? 'Không tìm thấy ứng dụng nào phù hợp.'
            : 'No matching pre-installed apps found.'}
        </div>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(310px,1fr))] gap-3">
          {filteredPackages.map((pkg) => {
            const isSelected = selectedNames.has(pkg.name);
            return (
              <div
                key={pkg.name}
                onClick={() => handleToggle(pkg.name)}
                className={`group p-4 rounded-xl border motion-interactive cursor-pointer flex flex-col justify-between gap-3 select-none active:scale-98 ${
                  isSelected
                    ? 'border-sky-500/35 bg-sky-500/5 hover:bg-sky-500/8 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]'
                    : 'bg-white/3 hover:bg-white/5 border-white/7 hover:border-white/14 shadow-[inset_0_1px_0_rgba(255,255,255,0.03)]'
                }`}
              >
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0 space-y-1">
                    <div
                      className="text-[13.5px] font-semibold text-zinc-100 leading-snug truncate"
                      title={pkg.display_name}
                    >
                      {pkg.display_name}
                    </div>
                    <p
                      className="text-[11px] font-mono text-zinc-500 truncate"
                      title={pkg.package_full_name}
                    >
                      {pkg.name}
                    </p>
                  </div>

                  {/* Checkbox UI */}
                  <button
                    type="button"
                    role="checkbox"
                    aria-checked={isSelected}
                    aria-label={pkg.display_name}
                    onClick={(e) => {
                      e.stopPropagation();
                      handleToggle(pkg.name);
                    }}
                    className={`w-5 h-5 rounded-md border flex items-center justify-center shrink-0 mt-0.5 cursor-pointer motion-interactive ${
                      isSelected
                        ? 'bg-sky-500 border-sky-400 text-white shadow-[0_0_10px_rgba(14,165,233,0.25)]'
                        : 'border-white/20 bg-white/4 hover:border-white/35 group-hover:border-white/35'
                    }`}
                  >
                    {isSelected && <Check className="w-3.5 h-3.5 stroke-[2.5] text-white" />}
                  </button>
                </div>

                {pkg.is_recommended && (
                  <div className="flex items-center justify-between pt-2 border-t border-white/6">
                    <div className="flex items-center gap-1.5 text-[11px] text-zinc-400">
                      <span className="w-1.5 h-1.5 rounded-full shrink-0 bg-zinc-200" />
                      <span>{lang === 'vi' ? 'Khuyên gỡ' : 'Recommended'}</span>
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};

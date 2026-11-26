import React, { useState, useEffect, useMemo } from 'react';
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
} from 'lucide-react';
import type { AppxPackageInfo, Language } from '../../types';

interface AppxPackagesPanelProps {
  dryRun: boolean;
  lang: Language;
}

export const AppxPackagesPanel: React.FC<AppxPackagesPanelProps> = ({ dryRun, lang }) => {
  const [packages, setPackages] = useState<AppxPackageInfo[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedNames, setSelectedNames] = useState<Set<string>>(new Set());
  const [isRemoving, setIsRemoving] = useState(false);
  const [removalResult, setRemovalResult] = useState<string | null>(null);

  const loadPackages = React.useCallback(async () => {
    setLoading(true);
    setError(null);
    setRemovalResult(null);
    try {
      const res = await invoke<AppxPackageInfo[]>('scan_installed_appx');
      setPackages(res);
      const recommended = res.filter((p) => p.is_recommended).map((p) => p.name);
      setSelectedNames(new Set(recommended));
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      console.warn('Scan AppX fallback (browser preview):', msg);
      const mockList: AppxPackageInfo[] = [
        {
          name: 'Microsoft.BingNews',
          display_name: 'Tin tức & Báo chí (Bing News)',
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
          display_name: 'Microsoft Outlook (Bản mới / Web wrapper)',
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
      setPackages(mockList);
      setSelectedNames(new Set(mockList.filter((p) => p.is_recommended).map((p) => p.name)));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    queueMicrotask(() => {
      loadPackages();
    });
  }, [loadPackages]);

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
    setSelectedNames((prev) => {
      const next = new Set(prev);
      if (next.has(name)) {
        next.delete(name);
      } else {
        next.add(name);
      }
      return next;
    });
  };

  const handleSelectRecommended = () => {
    const recommended = packages.filter((p) => p.is_recommended).map((p) => p.name);
    setSelectedNames(new Set(recommended));
  };

  const handleSelectAll = () => {
    setSelectedNames(new Set(filteredPackages.map((p) => p.name)));
  };

  const handleDeselectAll = () => {
    setSelectedNames(new Set());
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
            ? `[Thử nghiệm] Đã mô phỏng gỡ bỏ thành công ${count} ứng dụng UWP. Hệ thống hoàn toàn nguyên vẹn.`
            : `[Dry-Run] Simulated removal of ${count} UWP apps. Your system is completely untouched.`
          : lang === 'vi'
            ? `Đã gỡ bỏ thành công ${count} ứng dụng UWP đã chọn qua 2 lớp.`
            : `Successfully uninstalled ${count} selected UWP packages.`
      );

      if (!dryRun) {
        setPackages((prev) => prev.filter((p) => !selectedNames.has(p.name)));
        setSelectedNames(new Set());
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
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pb-2.5 border-b border-white/6">
        <div className="flex items-center gap-3 min-w-0">
          <div className="w-8 h-8 rounded-lg bg-white/5 border border-white/8 flex items-center justify-center shrink-0">
            <Package className="w-4 h-4 text-sky-400" />
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h2 className="text-sm font-semibold text-white tracking-tight">
                {lang === 'vi' ? 'Chọn lọc gói ứng dụng AppX' : 'Detailed AppX Package Selector'}
              </h2>
              <span className="text-[11px] px-1.5 py-0.5 rounded-md bg-white/5 text-slate-300 font-mono border border-white/8">
                {selectedNames.size}/{packages.length}
              </span>
            </div>
            <p className="text-xs text-slate-400 mt-0.5 line-clamp-1">
              {lang === 'vi'
                ? 'Chọn riêng từng ứng dụng UWP cài sẵn muốn gỡ bỏ an toàn 2 lớp (User & Provisioned).'
                : 'Select individual pre-installed UWP packages to safely uninstall across User and Provisioned layers.'}
            </p>
          </div>
        </div>

        <button
          type="button"
          onClick={loadPackages}
          disabled={loading || isRemoving}
          className="inline-flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium bg-white/6 hover:bg-white/12 text-slate-200 hover:text-white border border-white/10 transition-all duration-150 active:scale-98 shrink-0 disabled:opacity-50"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${loading ? 'animate-spin text-sky-400' : ''}`} />
          <span>{lang === 'vi' ? 'Quét lại' : 'Rescan'}</span>
        </button>
      </div>

      {/* Hard Whitelist Protection Strip */}
      <div className="px-4 py-2.5 rounded-xl bg-white/3 border border-white/6 flex items-center gap-2.5 text-xs text-slate-400">
        <ShieldCheck className="w-4 h-4 text-emerald-400 shrink-0" />
        <span>
          {lang === 'vi'
            ? 'Bảo vệ Whitelist: Microsoft Store, Winget, Edge WebView2, UI.Xaml và các framework hệ thống được khóa an toàn và ẩn khỏi danh sách.'
            : 'Whitelist Protected: Microsoft Store, Winget, Edge WebView2, UI.Xaml, and core system frameworks are locked and hidden.'}
        </span>
      </div>

      {/* Toolbar: Search + Quick Selection + Primary Uninstall Action */}
      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex flex-wrap items-center gap-2">
          <div className="relative w-56">
            <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={lang === 'vi' ? 'Tìm gói ứng dụng...' : 'Search packages...'}
              className="w-full pl-8 pr-3 py-1.5 rounded-xl bg-white/4 backdrop-blur-md border border-white/8 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-sky-400/40 transition-colors"
            />
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              onClick={handleSelectRecommended}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium bg-sky-500/18 hover:bg-sky-500/25 text-sky-200 border border-sky-400/40 transition-all duration-150 active:scale-98"
            >
              <Sparkles className="w-3.5 h-3.5 text-sky-400" />
              <span>{lang === 'vi' ? 'Khuyên gỡ' : 'Recommended'}</span>
            </button>
            <button
              type="button"
              onClick={handleSelectAll}
              className="px-3 py-1.5 rounded-xl text-xs font-medium bg-white/8 hover:bg-white/14 text-white border border-white/14 transition-all duration-150 active:scale-98"
            >
              {lang === 'vi' ? 'Chọn tất cả' : 'Select All'}
            </button>
            <button
              type="button"
              onClick={handleDeselectAll}
              className="px-3 py-1.5 rounded-xl text-xs font-medium bg-white/8 hover:bg-white/14 text-white border border-white/14 transition-all duration-150 active:scale-98"
            >
              {lang === 'vi' ? 'Bỏ chọn hết' : 'Deselect All'}
            </button>
          </div>
        </div>

        <button
          type="button"
          onClick={handleExecuteRemoval}
          disabled={selectedNames.size === 0 || isRemoving || loading}
          className={`inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-150 active:scale-98 ${
            selectedNames.size === 0 || isRemoving || loading
              ? 'bg-white/5 text-slate-500 border border-white/6 cursor-not-allowed'
              : 'bg-linear-to-b from-sky-400 to-blue-600 hover:from-sky-300 hover:to-blue-500 text-slate-950 shadow-[inset_0_1px_0_rgba(255,255,255,0.4),0_6px_20px_rgba(14,165,233,0.28)]'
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
        <div className="p-3.5 rounded-xl bg-emerald-500/10 border border-emerald-500/25 text-emerald-300 text-xs flex items-center gap-2">
          <ShieldCheck className="w-4 h-4 shrink-0 text-emerald-400" />
          <span>{removalResult}</span>
        </div>
      )}

      {error && (
        <div className="p-3.5 rounded-xl bg-rose-500/10 border border-rose-500/25 text-rose-300 text-xs flex items-center gap-2">
          <AlertCircle className="w-4 h-4 shrink-0 text-rose-400" />
          <span>{error}</span>
        </div>
      )}

      {/* Full-Fluid Grid of UWP Apps */}
      {loading ? (
        <div className="py-16 flex flex-col items-center justify-center gap-3 text-slate-400 rounded-2xl bg-white/3 border border-white/6">
          <Loader2 className="w-6 h-6 text-sky-400 animate-spin" />
          <span className="text-xs">
            {lang === 'vi'
              ? 'Đang quét danh sách ứng dụng UWP trên máy...'
              : 'Scanning installed UWP packages...'}
          </span>
        </div>
      ) : filteredPackages.length === 0 ? (
        <div className="py-14 text-center rounded-2xl bg-white/3 border border-white/6 text-xs text-slate-400">
          {lang === 'vi'
            ? 'Không tìm thấy gói ứng dụng nào phù hợp.'
            : 'No matching AppX packages found.'}
        </div>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(310px,1fr))] gap-3">
          {filteredPackages.map((pkg) => {
            const isSelected = selectedNames.has(pkg.name);
            return (
              <div
                key={pkg.name}
                onClick={() => handleToggle(pkg.name)}
                className={`p-4 rounded-xl border transition-all duration-150 cursor-pointer flex flex-col justify-between gap-3 select-none active:scale-98 ${
                  isSelected
                    ? 'bg-white/6 hover:bg-white/8 border-white/14 shadow-[inset_0_1px_0_rgba(255,255,255,0.1)]'
                    : 'bg-white/3 hover:bg-white/5 border-white/6 hover:border-white/12 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]'
                }`}
              >
                <div className="flex items-start justify-between gap-3">
                  <div className="min-w-0 space-y-1">
                    <div className="text-[13.5px] font-semibold text-slate-100 leading-snug truncate" title={pkg.display_name}>
                      {pkg.display_name}
                    </div>
                    <p
                      className="text-[11px] font-mono text-slate-500 truncate"
                      title={pkg.package_full_name}
                    >
                      {pkg.name}
                    </p>
                  </div>

                  {/* iOS Toggle Switch */}
                  <div className="shrink-0 pt-0.5" onClick={(e) => e.stopPropagation()}>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={isSelected}
                      onClick={() => handleToggle(pkg.name)}
                      className={`relative inline-flex h-5 w-9 items-center rounded-full border transition-colors duration-200 focus:outline-none ${
                        isSelected
                          ? 'bg-sky-500/80 border-sky-400/30'
                          : 'bg-white/10 border-white/8'
                      }`}
                    >
                      <span
                        className={`inline-block h-3.5 w-3.5 transform rounded-full transition-all duration-200 ${
                          isSelected
                            ? 'translate-x-4.5 bg-white shadow-xs'
                            : 'translate-x-0.5 bg-white/70'
                        }`}
                      />
                    </button>
                  </div>
                </div>

                <div className="flex items-center justify-between pt-2 border-t border-white/5">
                  <div className="flex items-center gap-1.5 text-[11px] text-slate-400">
                    <span
                      className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                        pkg.is_recommended ? 'bg-emerald-400' : 'bg-sky-400'
                      }`}
                    />
                    <span>
                      {pkg.is_recommended
                        ? lang === 'vi'
                          ? 'Khuyên gỡ'
                          : 'Recommended'
                        : lang === 'vi'
                          ? 'Tùy chọn'
                          : 'Optional'}
                    </span>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};

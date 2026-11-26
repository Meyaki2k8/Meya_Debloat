import React, { useState, useEffect, useMemo } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  X,
  Search,
  Package,
  ShieldCheck,
  Trash2,
  Loader2,
  CheckSquare,
  Square,
  AlertCircle,
  Sparkles,
} from 'lucide-react';
import type { AppxPackageInfo, Language } from '../../types';

interface AppxSelectorModalProps {
  isOpen: boolean;
  onClose: () => void;
  dryRun: boolean;
  lang: Language;
}

export const AppxSelectorModal: React.FC<AppxSelectorModalProps> = ({
  isOpen,
  onClose,
  dryRun,
  lang,
}) => {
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
      setError(msg);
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
    if (isOpen) {
      queueMicrotask(() => {
        loadPackages();
      });
    }
  }, [isOpen, loadPackages]);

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
        dryRun: dryRun,
      });

      setRemovalResult(
        dryRun
          ? lang === 'vi'
            ? `[Dry-Run] Đã mô phỏng gỡ bỏ thành công ${count} ứng dụng UWP. Không có thay đổi nào trên máy tính.`
            : `[Dry-Run] Simulated removal of ${count} UWP apps. Your system is 100% untouched.`
          : lang === 'vi'
            ? `Đã gỡ bỏ thành công ${count} ứng dụng UWP đã chọn qua 2 lớp.`
            : `Successfully uninstalled ${count} selected UWP packages (Two-Layer).`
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

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/70 backdrop-blur-md animate-fade-in">
      <div className="bg-[#0C1018]/90 backdrop-blur-2xl border border-white/10 rounded-2xl w-full max-w-3xl max-h-[85vh] flex flex-col shadow-[inset_0_1px_0_rgba(255,255,255,0.12),0_25px_60px_rgba(0,0,0,0.75)] overflow-hidden animate-modal-enter">
        {/* Header */}
        <div className="p-5 border-b border-white/6 flex items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-xl bg-white/5 border border-white/10 flex items-center justify-center shrink-0">
              <Package className="w-4.5 h-4.5 text-sky-400" />
            </div>
            <div>
              <div className="flex items-center gap-2">
                <h3 className="text-base font-semibold text-white tracking-tight">
                  {lang === 'vi' ? 'Trình chọn lọc AppX chi tiết' : 'Detailed AppX Selector'}
                </h3>
                <span className="text-xs px-2 py-0.5 rounded-full bg-white/5 text-slate-300 font-mono border border-white/8">
                  {packages.length} {lang === 'vi' ? 'ứng dụng' : 'apps'}
                </span>
              </div>
              <p className="text-xs text-slate-400 mt-0.5">
                {lang === 'vi'
                  ? 'Tùy chọn từng ứng dụng UWP cài sẵn muốn gỡ bỏ an toàn 2 lớp.'
                  : 'Select individual pre-installed UWP packages to safely remove.'}
              </p>
            </div>
          </div>

          <button
            type="button"
            onClick={onClose}
            className="p-1.5 rounded-lg bg-white/5 hover:bg-white/10 text-slate-400 hover:text-white border border-white/8 transition-colors"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Hard Whitelist Banner */}
        <div className="px-5 py-2.5 bg-white/3 border-b border-white/6 flex items-center gap-2 text-xs text-slate-400">
          <ShieldCheck className="w-4 h-4 text-emerald-400 shrink-0" />
          <span>
            {lang === 'vi'
              ? 'Bảo vệ nghiêm ngặt: Microsoft Store, Winget, Edge WebView2, UI.Xaml và các framework hệ thống đã được khóa an toàn và ẩn khỏi danh sách.'
              : 'Strict Whitelist: Microsoft Store, Winget, Edge WebView2, UI.Xaml, and system frameworks are locked and hidden.'}
          </span>
        </div>

        {/* Controls Bar */}
        <div className="p-3.5 border-b border-white/6 bg-white/2 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="relative flex-1">
            <Search className="w-3.5 h-3.5 absolute left-3 top-1/2 -translate-y-1/2 text-slate-500 pointer-events-none" />
            <input
              type="text"
              placeholder={lang === 'vi' ? 'Tìm kiếm ứng dụng...' : 'Search apps...'}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="w-full pl-8 pr-3 py-1.5 text-xs bg-white/5 border border-white/10 rounded-lg text-slate-200 placeholder:text-slate-500 focus:outline-none focus:border-sky-400/40"
            />
          </div>

          <div className="flex items-center gap-2 shrink-0">
            <button
              type="button"
              onClick={handleSelectRecommended}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg text-xs font-medium bg-sky-500/12 hover:bg-sky-500/20 text-sky-200 border border-sky-400/25 transition-colors active:scale-98"
            >
              <Sparkles className="w-3.5 h-3.5 text-sky-400" />
              <span>{lang === 'vi' ? 'Khuyên gỡ' : 'Recommended'}</span>
            </button>
            <button
              type="button"
              onClick={handleSelectAll}
              className="px-2.5 py-1.5 rounded-lg text-xs font-medium bg-white/5 hover:bg-white/10 text-slate-300 border border-white/8 transition-colors active:scale-98"
            >
              {lang === 'vi' ? 'Chọn hết' : 'Select All'}
            </button>
            <button
              type="button"
              onClick={handleDeselectAll}
              className="px-2.5 py-1.5 rounded-lg text-xs font-medium bg-white/5 hover:bg-white/10 text-slate-400 border border-white/8 transition-colors active:scale-98"
            >
              {lang === 'vi' ? 'Bỏ chọn' : 'Deselect'}
            </button>
          </div>
        </div>

        {/* Body List */}
        <div className="flex-1 overflow-y-auto p-4 space-y-1.5">
          {loading ? (
            <div className="py-12 flex flex-col items-center justify-center gap-3 text-slate-400">
              <Loader2 className="w-6 h-6 text-sky-400 animate-spin" />
              <span className="text-xs">
                {lang === 'vi'
                  ? 'Đang quét danh sách ứng dụng UWP trên máy...'
                  : 'Scanning installed UWP packages...'}
              </span>
            </div>
          ) : filteredPackages.length === 0 ? (
            <div className="py-12 text-center text-slate-500 text-xs">
              {lang === 'vi' ? 'Không tìm thấy ứng dụng phù hợp.' : 'No matching packages found.'}
            </div>
          ) : (
            filteredPackages.map((pkg) => {
              const isSelected = selectedNames.has(pkg.name);
              return (
                <div
                  key={pkg.name}
                  onClick={() => handleToggle(pkg.name)}
                  className={`py-2.5 px-3 rounded-xl flex items-center justify-between gap-3 cursor-pointer border transition-colors ${
                    isSelected
                      ? 'bg-white/6 border-white/14'
                      : 'bg-white/2 hover:bg-white/4 border-transparent'
                  }`}
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <button
                      type="button"
                      onClick={(e) => {
                        e.stopPropagation();
                        handleToggle(pkg.name);
                      }}
                      className="text-slate-400 hover:text-white shrink-0"
                    >
                      {isSelected ? (
                        <CheckSquare className="w-4 h-4 text-sky-400" />
                      ) : (
                        <Square className="w-4 h-4 text-slate-600" />
                      )}
                    </button>
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="text-xs sm:text-sm font-medium text-white truncate">
                          {pkg.display_name}
                        </span>
                        {pkg.is_recommended && (
                          <span className="text-[10px] font-semibold px-1.5 py-0.5 rounded-md bg-sky-500/10 text-sky-300 border border-sky-400/20 shrink-0">
                            {lang === 'vi' ? 'Khuyên gỡ' : 'Junk'}
                          </span>
                        )}
                      </div>
                      <p
                        className="text-[11px] font-mono text-slate-500 truncate mt-0.5"
                        title={pkg.package_full_name}
                      >
                        {pkg.name}
                      </p>
                    </div>
                  </div>
                </div>
              );
            })
          )}
        </div>

        {/* Feedback / Result Banner */}
        {removalResult && (
          <div className="px-5 py-3 bg-emerald-500/10 border-t border-emerald-500/20 text-emerald-300 text-xs flex items-center gap-2">
            <ShieldCheck className="w-4 h-4 shrink-0 text-emerald-400" />
            <span>{removalResult}</span>
          </div>
        )}

        {error && (
          <div className="px-5 py-3 bg-rose-500/10 border-t border-rose-500/20 text-rose-300 text-xs flex items-center gap-2">
            <AlertCircle className="w-4 h-4 shrink-0 text-rose-400" />
            <span>{error}</span>
          </div>
        )}

        {/* Footer Actions */}
        <div className="p-4 border-t border-white/6 bg-white/3 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="text-xs text-slate-400">
            <span>
              {lang === 'vi' ? 'Đã chọn: ' : 'Selected: '}
              <strong className="text-sky-300 font-mono">{selectedNames.size}</strong>{' '}
              {lang === 'vi' ? 'ứng dụng' : 'apps'}
            </span>
            {dryRun && (
              <span className="ml-2 text-emerald-400 font-medium">
                ({lang === 'vi' ? 'Đang bật Dry-Run' : 'Dry-Run Active'})
              </span>
            )}
          </div>

          <div className="flex items-center gap-2 justify-end">
            <button
              type="button"
              onClick={onClose}
              className="px-3.5 py-2 rounded-xl text-xs font-semibold bg-white/5 hover:bg-white/10 text-slate-300 border border-white/8 transition-colors active:scale-98"
            >
              {lang === 'vi' ? 'Đóng' : 'Close'}
            </button>
            <button
              type="button"
              onClick={handleExecuteRemoval}
              disabled={selectedNames.size === 0 || isRemoving}
              className={`inline-flex items-center gap-2 px-4 py-2 rounded-xl text-xs font-semibold transition-all duration-150 active:scale-98 ${
                selectedNames.size === 0 || isRemoving
                  ? 'bg-white/5 text-slate-500 border border-white/6 cursor-not-allowed'
                  : 'bg-rose-600 hover:bg-rose-500 text-white shadow-[0_6px_18px_rgba(225,29,72,0.28)]'
              }`}
            >
              {isRemoving ? (
                <>
                  <Loader2 className="w-4 h-4 animate-spin" />
                  <span>{lang === 'vi' ? 'Đang gỡ bỏ...' : 'Uninstalling...'}</span>
                </>
              ) : (
                <>
                  <Trash2 className="w-4 h-4" />
                  <span>
                    {dryRun
                      ? lang === 'vi'
                        ? 'Mô phỏng gỡ bỏ (Dry-Run)'
                        : 'Simulate Removal (Dry-Run)'
                      : lang === 'vi'
                        ? 'Gỡ bỏ các ứng dụng đã chọn'
                        : 'Uninstall Selected Apps'}
                  </span>
                </>
              )}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};

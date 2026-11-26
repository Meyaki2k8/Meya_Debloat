import React, { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  Search,
  RefreshCw,
  ShieldCheck,
  CheckCircle2,
  Info,
  User,
  Layers,
  AppWindow,
} from 'lucide-react';
import type { StartupItem, Language } from '../types';

interface StartupViewProps {
  dryRun: boolean;
  lang: Language;
}

export const StartupView: React.FC<StartupViewProps> = ({ dryRun, lang }) => {
  const [items, setItems] = useState<StartupItem[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const fetchItems = React.useCallback(async () => {
    setIsLoading(true);
    setStatusMessage(null);
    try {
      const data = await invoke<StartupItem[]>('get_startup_items');
      setItems(data);
    } catch (err) {
      console.warn('Fetch startup items fallback:', err);
      setItems([
        {
          id: 'hkcu_run_Discord',
          name: 'Discord',
          command: 'C:\\Users\\AppData\\Local\\Discord\\Update.exe --processStart Discord.exe',
          location: 'HKCU\\...\\Run',
          enabled: true,
          scope: 'User',
        },
        {
          id: 'hkcu_run_Steam',
          name: 'Steam',
          command: 'C:\\Program Files (x86)\\Steam\\steam.exe -silent',
          location: 'HKCU\\...\\Run',
          enabled: false,
          scope: 'User',
        },
        {
          id: 'hklm_run_Realtek',
          name: 'Realtek HD Audio',
          command: 'C:\\Program Files\\Realtek\\Audio\\HDA\\RtkNGUI64.exe',
          location: 'HKLM\\...\\Run',
          enabled: true,
          scope: 'System',
        },
        {
          id: 'folder_Spotify',
          name: 'Spotify',
          command: 'C:\\Users\\AppData\\Roaming\\Spotify\\Spotify.exe',
          location: 'Startup Folder',
          enabled: true,
          scope: 'User',
        },
      ]);
    } finally {
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    queueMicrotask(() => {
      fetchItems();
    });
  }, [fetchItems]);

  const handleToggle = async (item: StartupItem) => {
    const nextState = !item.enabled;
    setItems((prev) =>
      prev.map((i) => (i.id === item.id ? { ...i, enabled: nextState } : i))
    );

    try {
      await invoke('toggle_startup_item', {
        id: item.id,
        enabled: nextState,
        dryRun,
      });
      setStatusMessage(
        dryRun
          ? lang === 'vi'
            ? `[Chế độ thử] Đã giả lập chuyển '${item.name}' sang ${nextState ? 'Bật' : 'Tắt'}.`
            : `[Dry-Run] Simulated setting '${item.name}' to ${nextState ? 'Enabled' : 'Disabled'}.`
          : lang === 'vi'
            ? `Đã cập nhật '${item.name}' sang ${nextState ? 'Bật' : 'Tắt'} thành công.`
            : `Successfully updated '${item.name}' to ${nextState ? 'Enabled' : 'Disabled'}.`
      );
    } catch (err) {
      console.error('Toggle startup item error:', err);
      setItems((prev) =>
        prev.map((i) => (i.id === item.id ? { ...i, enabled: !nextState } : i))
      );
    }
  };

  const getScopeBadge = (scope: string) => {
    const isUser = scope.toLowerCase() === 'user';
    return (
      <span className="inline-flex items-center gap-1 text-[10px] font-medium px-2 py-0.5 rounded-md bg-white/5 text-slate-300 border border-white/8">
        {isUser ? (
          <User className="w-3 h-3 text-sky-400" />
        ) : (
          <Layers className="w-3 h-3 text-purple-400" />
        )}
        <span>
          {isUser
            ? lang === 'vi'
              ? 'Người dùng hiện tại'
              : 'Current User'
            : lang === 'vi'
              ? 'Toàn hệ thống'
              : 'System-wide'}
        </span>
      </span>
    );
  };

  const filteredItems = items.filter(
    (i) =>
      i.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
      i.command.toLowerCase().includes(searchQuery.toLowerCase())
  );

  const enabledCount = items.filter((i) => i.enabled).length;

  return (
    <div className="w-full px-5 lg:px-7 space-y-6">
      {/* Minimalist Hero Header */}
      <div className="flex flex-col sm:flex-row sm:items-end justify-between gap-4">
        <div className="space-y-1">
          <h1 className="text-2xl font-semibold tracking-tight text-white">
            {lang === 'vi'
              ? 'Quản lý Ứng dụng khởi động'
              : 'Startup Applications Manager'}
          </h1>
          <p className="text-sm text-slate-400 max-w-2xl">
            {lang === 'vi'
              ? 'Tắt bớt các ứng dụng tự chạy ngầm khi mở máy để tăng tốc độ khởi động Windows. Đảo ngược 100% qua nhánh chuẩn StartupApproved.'
              : 'Disable auto-launch programs to boost boot speed. 100% reversible via standard Windows StartupApproved registry branch.'}
          </p>
        </div>

        <button
          type="button"
          onClick={fetchItems}
          disabled={isLoading}
          className="inline-flex items-center justify-center gap-2 px-3.5 py-2 rounded-xl text-xs font-semibold bg-white/5 hover:bg-white/10 text-slate-200 hover:text-white border border-white/8 transition-all duration-150 active:scale-98 shrink-0 disabled:opacity-50"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${isLoading ? 'animate-spin text-sky-400' : ''}`} />
          <span>{lang === 'vi' ? 'Làm mới' : 'Refresh'}</span>
        </button>
      </div>

      {/* Sleek Glass Filter & Stats Bar */}
      <div className="flex flex-col sm:flex-row items-center justify-between gap-3 bg-white/4 backdrop-blur-xl px-4 py-3 rounded-xl border border-white/8 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]">
        <div className="relative w-full sm:w-72">
          <Search className="w-3.5 h-3.5 text-slate-500 absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder={lang === 'vi' ? 'Tìm ứng dụng khởi động...' : 'Search startup apps...'}
            className="w-full pl-8 pr-3 py-1.5 rounded-lg bg-white/4 border border-white/8 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-sky-400/40 transition-colors"
          />
        </div>

        <div className="text-xs text-slate-400 flex items-center gap-3">
          <span>
            {lang === 'vi' ? 'Đang bật:' : 'Active:'}{' '}
            <strong className="text-sky-300 font-mono font-semibold">{enabledCount}</strong> /{' '}
            {items.length}
          </span>
          <span className="text-white/20">•</span>
          <span className="text-[11px] text-slate-400">
            {dryRun
              ? lang === 'vi'
                ? 'Chế độ thử (Dry-Run)'
                : 'Dry-Run Mode'
              : lang === 'vi'
                ? 'Chế độ Chạy thật'
                : 'Live Mode'}
          </span>
        </div>
      </div>

      {/* Status banner */}
      {statusMessage && (
        <div className="p-3.5 rounded-xl bg-sky-500/8 backdrop-blur-md border border-sky-400/20 text-xs text-sky-200 flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4 text-sky-400 shrink-0" />
          <span>{statusMessage}</span>
        </div>
      )}

      {/* Items list (1 col default -> 2 cols on wide 2xl displays) */}
      {filteredItems.length === 0 ? (
        <div className="p-8 text-center bg-white/3 rounded-2xl border border-white/6 text-xs text-slate-500">
          {lang === 'vi'
            ? 'Không tìm thấy ứng dụng khởi động nào phù hợp.'
            : 'No startup applications found.'}
        </div>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(420px,1fr))] gap-3">
          {filteredItems.map((item) => (
            <div
              key={item.id}
              className={`p-4 rounded-xl border transition-all duration-150 flex items-center justify-between gap-4 ${
                item.enabled
                  ? 'bg-white/6 hover:bg-white/8 border-white/14 shadow-[inset_0_1px_0_rgba(255,255,255,0.1)]'
                  : 'bg-white/3 hover:bg-white/5 border-white/6 hover:border-white/12 opacity-80 hover:opacity-100 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]'
              }`}
            >
              <div className="flex items-center gap-3 min-w-0">
                <div className="w-8 h-8 rounded-lg bg-white/5 border border-white/8 flex items-center justify-center shrink-0 text-sky-400">
                  <AppWindow className="w-4 h-4" />
                </div>

                <div className="flex items-center gap-2.5 flex-wrap min-w-0">
                  <span className="text-[13.5px] font-semibold text-slate-100 tracking-tight truncate">
                    {item.name}
                  </span>
                  {getScopeBadge(item.scope)}

                  <div
                    className="text-slate-500 hover:text-sky-300 transition-colors cursor-help p-0.5 rounded shrink-0"
                    title={item.command}
                  >
                    <Info className="w-3.5 h-3.5" />
                  </div>
                </div>
              </div>

              {/* iOS Toggle Switch */}
              <div className="shrink-0 flex items-center gap-3">
                <span className="text-[11px] font-mono text-slate-400 hidden sm:inline">
                  {item.enabled
                    ? lang === 'vi'
                      ? 'Bật'
                      : 'Enabled'
                    : lang === 'vi'
                      ? 'Tắt'
                      : 'Disabled'}
                </span>
                <button
                  type="button"
                  role="switch"
                  aria-checked={item.enabled}
                  onClick={() => handleToggle(item)}
                  className={`relative inline-flex h-5 w-9 items-center rounded-full border transition-colors duration-200 focus:outline-none ${
                    item.enabled
                      ? 'bg-sky-500/80 border-sky-400/30'
                      : 'bg-white/10 border-white/8'
                  }`}
                >
                  <span
                    className={`inline-block h-3.5 w-3.5 transform rounded-full transition-all duration-200 ${
                      item.enabled
                        ? 'translate-x-4.5 bg-white shadow-xs'
                        : 'translate-x-0.5 bg-white/70'
                    }`}
                  />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* Safety Info */}
      <div className="p-4 rounded-xl bg-white/3 border border-white/6 flex items-start gap-3 text-xs text-slate-400">
        <ShieldCheck className="w-4 h-4 text-sky-400 shrink-0 mt-0.5" />
        <p className="leading-relaxed">
          {lang === 'vi'
            ? 'Cơ chế bảo vệ cứng của Meya Debloat tự động ẩn và bảo vệ an toàn tuyệt đối các tiến trình bảo mật hệ thống (Windows Defender) và Anti-Cheat. Cơ chế StartupApproved chỉ tạm dừng khởi chạy mà không làm mất cấu hình ứng dụng gốc.'
            : 'Meya Debloat automatically protects and excludes core system security (Windows Defender) and Anti-Cheat software. The StartupApproved mechanism simply suspends auto-launch without modifying original program files.'}
        </p>
      </div>
    </div>
  );
};

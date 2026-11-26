import React, { useState, useEffect } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  Rocket,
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
      // Mock data sạch, chuẩn hóa tên, không chứa anti-cheat/defender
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
      <span className="inline-flex items-center gap-1 text-[10px] font-medium px-2 py-0.5 rounded-md bg-white/[0.05] text-zinc-300 border border-white/[0.08]">
        {isUser ? <User className="w-3 h-3 text-sky-400" /> : <Layers className="w-3 h-3 text-purple-400" />}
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
    <div className="animate-tab-enter space-y-6 max-w-5xl mx-auto py-2">
      {/* Title & Action header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
        <div>
          <h2 className="text-xl font-bold text-white flex items-center gap-2.5">
            <Rocket className="w-5 h-5 text-sky-400" />
            <span>{lang === 'vi' ? 'Quản lý Ứng dụng khởi động cùng Windows' : 'Startup Applications Manager'}</span>
          </h2>
          <p className="text-xs text-zinc-400 mt-1 max-w-2xl">
            {lang === 'vi'
              ? 'Tắt bớt các ứng dụng tự chạy ngầm khi mở máy để tăng tốc độ khởi động Windows. Cơ chế đảo ngược 100% qua nhánh chuẩn StartupApproved.'
              : 'Disable auto-launch programs to boost boot speed. 100% reversible via standard Windows StartupApproved registry branch.'}
          </p>
        </div>

        <button
          onClick={fetchItems}
          disabled={isLoading}
          className="inline-flex items-center justify-center gap-2 px-3.5 py-2 rounded-xl text-xs font-semibold bg-white/[0.05] hover:bg-white/[0.09] text-zinc-200 hover:text-white border border-white/[0.08] transition-all duration-150 active:scale-[0.98] shrink-0 disabled:opacity-50"
        >
          <RefreshCw className={`w-3.5 h-3.5 ${isLoading ? 'animate-spin text-sky-400' : ''}`} />
          <span>{lang === 'vi' ? 'Làm mới' : 'Refresh'}</span>
        </button>
      </div>

      {/* Filter and stats bar: Kính mờ nhẹ */}
      <div className="flex flex-col sm:flex-row items-center justify-between gap-3 bg-[#0F131C]/80 backdrop-blur-md p-3.5 rounded-2xl border border-white/[0.08]">
        {/* Search */}
        <div className="relative w-full sm:w-72">
          <Search className="w-3.5 h-3.5 text-zinc-500 absolute left-3 top-1/2 -translate-y-1/2" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder={lang === 'vi' ? 'Tìm ứng dụng khởi động...' : 'Search startup apps...'}
            className="w-full pl-8 pr-3 py-1.5 rounded-lg bg-black/40 border border-white/[0.08] text-xs text-zinc-200 placeholder-zinc-500 focus:outline-none focus:border-sky-500/50 transition-colors"
          />
        </div>

        {/* Stats */}
        <div className="text-xs text-zinc-400 flex items-center gap-3">
          <span>
            {lang === 'vi' ? 'Đang bật:' : 'Active:'}{' '}
            <strong className="text-sky-300 font-mono font-bold">{enabledCount}</strong> / {items.length}
          </span>
          <span className="text-white/20">•</span>
          <span className="text-[11px] text-zinc-400">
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
        <div className="p-3.5 rounded-xl bg-sky-950/30 border border-sky-500/30 text-xs text-sky-200 flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4 text-sky-400 shrink-0" />
          <span>{statusMessage}</span>
        </div>
      )}

      {/* Items list */}
      <div className="space-y-2.5">
        {filteredItems.length === 0 ? (
          <div className="p-8 text-center bg-[#121723] rounded-2xl border border-white/[0.06] text-xs text-slate-500">
            {lang === 'vi' ? 'Không tìm thấy ứng dụng khởi động nào phù hợp.' : 'No startup applications found.'}
          </div>
        ) : (
          filteredItems.map((item) => (
            <div
              key={item.id}
              className={`p-3.5 sm:p-4 rounded-xl border transition-all duration-150 flex items-center justify-between gap-4 shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)] ${
                item.enabled
                  ? 'bg-[#121723] bg-sky-500/[0.04] border-sky-400/25'
                  : 'bg-[#121723] border-white/[0.06] hover:bg-[#161D2C] hover:border-white/[0.12] opacity-80 hover:opacity-100'
              }`}
            >
              <div className="flex items-center gap-3 min-w-0">
                <div className="w-8 h-8 rounded-lg bg-[#0E121B] border border-white/[0.06] flex items-center justify-center shrink-0 text-sky-400">
                  <AppWindow className="w-4 h-4" />
                </div>

                <div className="flex items-center gap-2.5 flex-wrap min-w-0">
                  <span className="text-[13.5px] font-semibold text-slate-100 tracking-tight whitespace-nowrap">
                    {item.name}
                  </span>
                  {getScopeBadge(item.scope)}

                  {/* Icon thông tin nhỏ: hover vào mới hiện tooltip đường dẫn lệnh gốc */}
                  <div
                    className="text-slate-500 hover:text-sky-300 transition-colors cursor-help p-0.5 rounded"
                    title={item.command}
                  >
                    <Info className="w-3.5 h-3.5" />
                  </div>
                </div>
              </div>

              {/* Toggle switch: Tinh tế w-9 h-5 */}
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
                  className={`relative inline-flex h-5 w-9 items-center rounded-full transition-colors duration-200 focus:outline-none ${
                    item.enabled ? 'bg-[#0284C7]' : 'bg-[#1D2433] border border-white/[0.08]'
                  }`}
                >
                  <span
                    className={`inline-block h-3.5 w-3.5 transform rounded-full transition-transform duration-200 ${
                      item.enabled ? 'translate-x-4.5 bg-[#F8FAFC] shadow-xs' : 'translate-x-0.5 bg-[#7B869C]'
                    }`}
                  />
                </button>
              </div>
            </div>
          ))
        )}
      </div>

      {/* Safety Info */}
      <div className="p-4 rounded-xl bg-[#0E121C] border border-white/[0.06] flex items-start gap-3 text-xs text-zinc-400">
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

import React, { useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Minus, Square, Copy, X, Shield, ShieldAlert, ShieldCheck } from 'lucide-react';
import type { Language } from '../../types';

interface TitleBarProps {
  isAdmin: boolean;
  dryRun: boolean | null;
  lang: Language;
  onToggleLang: () => void;
  onOpenAdminModal: () => void;
}

export const TitleBar: React.FC<TitleBarProps> = ({
  isAdmin,
  dryRun,
  lang,
  onToggleLang,
  onOpenAdminModal,
}) => {
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let active = true;

    const syncMaximized = async () => {
      try {
        const win = getCurrentWindow();
        const max = await win.isMaximized();
        if (active) setIsMaximized(max);

        unlisten = await win.onResized(async () => {
          try {
            const current = await win.isMaximized();
            if (active) setIsMaximized(current);
          } catch {
            // Ignore in browser preview
          }
        });
      } catch {
        // Ignore in browser preview
      }
    };

    syncMaximized();

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  const handleMinimize = async () => {
    try {
      await getCurrentWindow().minimize();
    } catch {
      // Ignore in browser preview
    }
  };

  const handleToggleMaximize = async () => {
    try {
      const win = getCurrentWindow();
      await win.toggleMaximize();
      const max = await win.isMaximized();
      setIsMaximized(max);
    } catch {
      // Ignore in browser preview
    }
  };

  const handleClose = async () => {
    try {
      await getCurrentWindow().close();
    } catch {
      // Ignore in browser preview
    }
  };

  return (
    <header
      data-tauri-drag-region
      className="h-12 shrink-0 w-full bg-[#07090D]/80 backdrop-blur-xl border-b border-white/6 flex items-center justify-between pl-4 select-none relative z-50"
    >
      {/* Left: Horizontal Brand Logo + Version Badge (draggable) */}
      <div
        data-tauri-drag-region
        className="flex items-center gap-2.5 min-w-0 h-full"
      >
        <img
          src="/meya-logo.png"
          alt="Meya Debloat"
          className="h-8 w-auto object-contain select-none pointer-events-none"
        />
        <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-white/5 text-slate-400 border border-white/8 shrink-0 pointer-events-none">
          v0.1.0
        </span>
      </div>

      {/* Center Drag Spacer */}
      <div data-tauri-drag-region className="flex-1 h-full min-w-4" />

      {/* Right: Status Pills + Language Segmented Pill + Windows 11 Controls (non-drag) */}
      <div className="flex items-center gap-2 h-full shrink-0">
        {/* Compact Status Group */}
        <div className="hidden sm:flex items-center gap-1.5">
          {isAdmin ? (
            <span className="inline-flex items-center gap-1 text-[11px] font-medium px-2 py-0.5 rounded-md bg-emerald-500/10 text-emerald-300 border border-emerald-500/20">
              <Shield className="w-3 h-3" />
              <span>{lang === 'vi' ? 'Quản trị' : 'Admin'}</span>
            </span>
          ) : (
            <button
              type="button"
              onClick={onOpenAdminModal}
              title={
                lang === 'vi'
                  ? 'Bấm để khởi động lại với quyền Quản trị'
                  : 'Click to relaunch as Administrator'
              }
              className="inline-flex items-center gap-1 text-[11px] font-medium px-2 py-0.5 rounded-md bg-amber-500/10 hover:bg-amber-500/20 text-amber-300 border border-amber-500/20 transition-all duration-150 active:scale-98"
            >
              <ShieldAlert className="w-3 h-3" />
              <span>{lang === 'vi' ? 'Cần Admin' : 'Needs Admin'}</span>
            </button>
          )}

          {dryRun !== null && (
            <span
              className={`inline-flex items-center gap-1 text-[11px] font-medium px-2 py-0.5 rounded-md border ${
                dryRun
                  ? 'bg-sky-500/10 text-sky-300 border-sky-500/20'
                  : 'bg-emerald-500/10 text-emerald-300 border-emerald-500/20'
              }`}
            >
              {dryRun ? (
                <>
                  <ShieldCheck className="w-3 h-3 text-sky-400" />
                  <span>{lang === 'vi' ? 'Thử nghiệm' : 'Dry-Run'}</span>
                </>
              ) : (
                <>
                  <span className="w-1.5 h-1.5 rounded-full bg-emerald-400" />
                  <span>{lang === 'vi' ? 'Chạy thật' : 'Live'}</span>
                </>
              )}
            </span>
          )}
        </div>

        {/* Language Segmented Pill VI | EN */}
        <div className="flex items-center p-0.5 rounded-lg bg-white/5 border border-white/8">
          <button
            type="button"
            onClick={() => {
              if (lang !== 'vi') onToggleLang();
            }}
            className={`px-2 py-0.5 rounded-md text-[11px] font-semibold transition-all duration-150 ${
              lang === 'vi'
                ? 'bg-white/12 text-white shadow-xs'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            VI
          </button>
          <button
            type="button"
            onClick={() => {
              if (lang !== 'en') onToggleLang();
            }}
            className={`px-2 py-0.5 rounded-md text-[11px] font-semibold transition-all duration-150 ${
              lang === 'en'
                ? 'bg-white/12 text-white shadow-xs'
                : 'text-slate-400 hover:text-slate-200'
            }`}
          >
            EN
          </button>
        </div>

        {/* Hairline separator */}
        <div className="w-px h-4 bg-white/8 ml-0.5" />

        {/* Windows 11 Window Controls */}
        <div className="flex items-center h-full">
          <button
            type="button"
            onClick={handleMinimize}
            aria-label={lang === 'vi' ? 'Thu nhỏ' : 'Minimize'}
            title={lang === 'vi' ? 'Thu nhỏ' : 'Minimize'}
            className="h-12 w-11 flex items-center justify-center text-slate-400 hover:text-white hover:bg-white/8 transition-colors duration-150"
          >
            <Minus className="w-3.5 h-3.5" />
          </button>

          <button
            type="button"
            onClick={handleToggleMaximize}
            aria-label={
              isMaximized
                ? lang === 'vi'
                  ? 'Khôi phục kích thước'
                  : 'Restore Down'
                : lang === 'vi'
                  ? 'Phóng to'
                  : 'Maximize'
            }
            title={
              isMaximized
                ? lang === 'vi'
                  ? 'Khôi phục'
                  : 'Restore'
                : lang === 'vi'
                  ? 'Phóng to'
                  : 'Maximize'
            }
            className="h-12 w-11 flex items-center justify-center text-slate-400 hover:text-white hover:bg-white/8 transition-colors duration-150"
          >
            {isMaximized ? (
              <Copy className="w-3 h-3" />
            ) : (
              <Square className="w-3 h-3" />
            )}
          </button>

          <button
            type="button"
            onClick={handleClose}
            aria-label={lang === 'vi' ? 'Đóng' : 'Close'}
            title={lang === 'vi' ? 'Đóng' : 'Close'}
            className="h-12 w-11 flex items-center justify-center text-slate-400 hover:text-white hover:bg-rose-500/80 transition-colors duration-150"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </header>
  );
};

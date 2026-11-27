import React, { useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { Minus, Square, Copy, X } from 'lucide-react';
import type { Language } from '../../types';

interface TitleBarProps {
  lang: Language;
  onToggleLang: () => void;
}

export const TitleBar: React.FC<TitleBarProps> = ({ lang, onToggleLang }) => {
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let active = true;

    const syncMaximized = async () => {
      try {
        const win = getCurrentWindow();
        const syncState = async () => {
          const current = await win.isMaximized();
          if (active) setIsMaximized(current);
        };

        const unlistenFn = await win.onResized(async () => {
          try {
            await syncState();
          } catch {
            // Ignore in browser preview
          }
        });

        if (!active) {
          unlistenFn();
          return;
        }
        unlisten = unlistenFn;

        await syncState();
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
      className="h-12 shrink-0 w-full bg-[#09090B]/85 backdrop-blur-xl border-b border-white/7 flex items-center justify-between pl-4 select-none relative z-50"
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
        <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-white/5 text-zinc-400 border border-white/8 shrink-0 pointer-events-none">
          v0.1.0
        </span>
      </div>

      {/* Center Drag Spacer */}
      <div data-tauri-drag-region className="flex-1 h-full min-w-4" />

      {/* Right: Language Segmented Pill + Windows Window Controls (non-drag) */}
      <div className="flex items-center gap-2 h-full shrink-0">
        {/* Language Segmented Pill VI | EN */}
        <div className="relative flex items-center p-0.5 rounded-lg bg-white/5 border border-white/8">
          <span
            aria-hidden="true"
            className="pointer-events-none absolute top-0.5 bottom-0.5 left-0.5 w-8 rounded-md bg-white/12 shadow-xs segmented-sliding-pill"
            style={{
              transform:
                lang === 'en' ? 'translate3d(100%, 0, 0)' : 'translate3d(0, 0, 0)',
            }}
          />
          <button
            type="button"
            onClick={() => {
              if (lang !== 'vi') onToggleLang();
            }}
            className={`relative z-10 w-8 py-0.5 rounded-md text-[11px] font-semibold cursor-pointer motion-interactive active:scale-96 ${
              lang === 'vi' ? 'text-white' : 'text-zinc-400 hover:text-zinc-200'
            }`}
          >
            VI
          </button>
          <button
            type="button"
            onClick={() => {
              if (lang !== 'en') onToggleLang();
            }}
            className={`relative z-10 w-8 py-0.5 rounded-md text-[11px] font-semibold cursor-pointer motion-interactive active:scale-96 ${
              lang === 'en' ? 'text-white' : 'text-zinc-400 hover:text-zinc-200'
            }`}
          >
            EN
          </button>
        </div>

        {/* Hairline separator */}
        <div className="w-px h-4 bg-white/8 ml-0.5" />

        {/* Windows Window Controls */}
        <div className="flex items-center h-full">
          <button
            type="button"
            onClick={handleMinimize}
            aria-label={lang === 'vi' ? 'Thu nhỏ' : 'Minimize'}
            title={lang === 'vi' ? 'Thu nhỏ' : 'Minimize'}
            className="h-12 w-11 flex items-center justify-center text-zinc-400 hover:text-white hover:bg-white/8 motion-interactive"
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
            className="h-12 w-11 flex items-center justify-center text-zinc-400 hover:text-white hover:bg-white/8 motion-interactive"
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
            className="h-12 w-11 flex items-center justify-center text-zinc-400 hover:text-white hover:bg-rose-500/80 motion-interactive"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </header>
  );
};

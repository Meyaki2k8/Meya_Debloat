import React from 'react';
import {
  Sparkles,
  Trash2,
  Rocket,
  Settings,
  Shield,
  ShieldAlert,
  ShieldCheck,
  Globe,
  SlidersHorizontal,
  Package,
  Layers,
  Bot,
  Cpu,
  Sliders,
} from 'lucide-react';
import type { NavigationTab, DebloatModule, Language } from '../../types';

interface SidebarProps {
  currentTab: NavigationTab;
  onTabChange: (tab: NavigationTab) => void;
  activeModuleId: string | null;
  onSelectModule: (moduleId: string | null) => void;
  modules: DebloatModule[];
  selectedIds: Set<string>;
  isAdmin: boolean;
  dryRun: boolean | null;
  onOpenAdminModal: () => void;
  lang: Language;
  onToggleLang: () => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  currentTab,
  onTabChange,
  activeModuleId,
  onSelectModule,
  modules,
  selectedIds,
  isAdmin,
  dryRun,
  onOpenAdminModal,
  lang,
  onToggleLang,
}) => {
  const getModuleIcon = (iconName: string) => {
    switch (iconName) {
      case 'Package':
        return <Package className="w-4 h-4" />;
      case 'Layers':
        return <Layers className="w-4 h-4" />;
      case 'Bot':
        return <Bot className="w-4 h-4" />;
      case 'Cpu':
        return <Cpu className="w-4 h-4" />;
      case 'Sliders':
        return <Sliders className="w-4 h-4" />;
      default:
        return <SlidersHorizontal className="w-4 h-4" />;
    }
  };

  // Tên module ngắn gọn không bị cắt chữ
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

  const totalSelected = selectedIds.size;
  const totalItems = modules.reduce((acc, m) => acc + m.items.length, 0);

  return (
    <aside className="w-[260px] shrink-0 bg-[#0B0E15]/85 backdrop-blur-md border-r border-white/[0.06] flex flex-col justify-between h-screen sticky top-0 select-none z-20">
      {/* Brand & Top Status */}
      <div className="p-4 space-y-3.5 overflow-y-auto">
        {/* Hàng đầu: Logo + Meya Debloat trọn 1 dòng + badge v0.1.0 */}
        <div className="flex items-center justify-between gap-2.5">
          <div className="flex items-center gap-2.5 min-w-0">
            <div className="w-8 h-8 rounded-lg bg-sky-500/10 border border-sky-500/25 flex items-center justify-center shrink-0 shadow-sm shadow-sky-500/10">
              <Sparkles className="w-4 h-4 text-sky-400" />
            </div>
            <span className="text-sm font-bold tracking-tight text-white whitespace-nowrap">
              Meya Debloat
            </span>
          </div>
          <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-white/[0.06] text-slate-400 border border-white/[0.08] shrink-0">
            v0.1.0
          </span>
        </div>

        {/* Hàng trạng thái: Admin + Chế độ chạy chuẩn song ngữ */}
        <div className="flex items-center gap-2 pt-2 border-t border-white/[0.06]">
          {/* Admin badge */}
          {isAdmin ? (
            <span className="inline-flex items-center gap-1 text-[10px] font-medium px-2 py-0.5 rounded-md bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
              <Shield className="w-3 h-3" />
              <span>{lang === 'vi' ? 'Quản trị' : 'Admin'}</span>
            </span>
          ) : (
            <button
              onClick={onOpenAdminModal}
              className="inline-flex items-center gap-1 text-[10px] font-medium px-2 py-0.5 rounded-md bg-amber-500/10 hover:bg-amber-500/20 text-amber-300 border border-amber-500/20 transition-all active:scale-[0.98]"
              title={lang === 'vi' ? 'Bấm để khởi động lại với quyền Quản trị' : 'Click to elevate to Admin'}
            >
              <ShieldAlert className="w-3 h-3" />
              <span>{lang === 'vi' ? 'Cần Admin' : 'Needs Admin'}</span>
            </button>
          )}

          {/* Dry Run status badge */}
          {dryRun !== null && (
            <span
              className={`inline-flex items-center gap-1 text-[10px] font-medium px-2 py-0.5 rounded-md border ${
                dryRun
                  ? 'bg-sky-500/10 text-sky-300 border-sky-500/25'
                  : 'bg-emerald-500/10 text-emerald-300 border-emerald-500/20'
              }`}
            >
              {dryRun ? (
                <>
                  <ShieldCheck className="w-3 h-3 text-sky-400" />
                  <span>{lang === 'vi' ? 'Thử nghiệm' : 'Dry-Run'}</span>
                </>
              ) : (
                <span>{lang === 'vi' ? 'Chạy thật' : 'Live'}</span>
              )}
            </span>
          )}
        </div>

        {/* Navigation Section */}
        <nav className="space-y-3 pt-1">
          {/* Group 1: Debloat modules */}
          <div className="space-y-1">
            <button
              onClick={() => {
                onTabChange('debloat');
                onSelectModule(null);
              }}
              className={`relative w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-all duration-150 active:scale-[0.985] ${
                currentTab === 'debloat' && activeModuleId === null
                  ? 'bg-sky-500/10 text-white border border-sky-500/30 shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)]'
                  : 'text-slate-300 hover:text-white hover:bg-white/[0.04]'
              }`}
            >
              {currentTab === 'debloat' && activeModuleId === null && (
                <span className="absolute left-0 top-1.5 bottom-1.5 w-[2px] bg-cyan-400 rounded-r" />
              )}
              <div className="flex items-center gap-2">
                <SlidersHorizontal className="w-4 h-4 text-sky-400" />
                <span>{lang === 'vi' ? 'Dọn dẹp hệ thống' : 'System Debloat'}</span>
              </div>
              <span className="text-[11px] font-mono px-1.5 py-0.5 rounded bg-black/40 text-slate-300 border border-white/[0.06]">
                {totalSelected}/{totalItems}
              </span>
            </button>

            {/* List 5 Debloat Modules */}
            <div className="pl-3 space-y-1 pt-1 border-l border-white/[0.06] ml-3">
              {modules.map((m) => {
                const count = m.items.filter((i) => selectedIds.has(i.id)).length;
                const isCurrentModule = currentTab === 'debloat' && activeModuleId === m.id;
                const shortName = getShortModuleName(m.id, m.name_vi, m.name_en);
                return (
                  <button
                    key={m.id}
                    onClick={() => {
                      onTabChange('debloat');
                      onSelectModule(m.id);
                    }}
                    className={`relative w-full flex items-center justify-between px-2.5 py-1.5 rounded-md text-[11px] font-medium transition-all duration-150 active:scale-[0.985] ${
                      isCurrentModule
                        ? 'bg-sky-500/[0.12] text-sky-200 border border-sky-400/25 font-semibold'
                        : 'text-slate-400 hover:text-slate-200 hover:bg-white/[0.03]'
                    }`}
                  >
                    {isCurrentModule && (
                      <span className="absolute left-0 top-1 bottom-1 w-[2px] bg-cyan-400 rounded-r" />
                    )}
                    <div className="flex items-center gap-2 min-w-0">
                      <span className={`${isCurrentModule ? 'text-sky-400' : 'text-slate-400'} shrink-0`}>
                        {getModuleIcon(m.icon)}
                      </span>
                      <span className="truncate whitespace-nowrap">{shortName}</span>
                    </div>
                    <span className="text-[10px] font-mono text-slate-400 shrink-0 ml-3">
                      {count}/{m.items.length}
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Group 2, 3, 4 tách biệt với nhóm 5 module con */}
          <div className="mt-4 pt-3 border-t border-white/[0.06] space-y-1">
            {/* System Cleaner */}
            <button
              onClick={() => onTabChange('cleaner')}
              className={`relative w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-all duration-150 active:scale-[0.985] ${
                currentTab === 'cleaner'
                  ? 'bg-sky-500/10 text-white border border-sky-500/30 shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)]'
                  : 'text-slate-300 hover:text-white hover:bg-white/[0.04]'
              }`}
            >
              {currentTab === 'cleaner' && (
                <span className="absolute left-0 top-1.5 bottom-1.5 w-[2px] bg-cyan-400 rounded-r" />
              )}
              <div className="flex items-center gap-2">
                <Trash2 className="w-4 h-4 text-slate-400" />
                <span>{lang === 'vi' ? 'Dọn rác bộ nhớ đệm' : 'System Cleaner'}</span>
              </div>
            </button>

            {/* Startup Apps */}
            <button
              onClick={() => onTabChange('startup')}
              className={`relative w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-all duration-150 active:scale-[0.985] ${
                currentTab === 'startup'
                  ? 'bg-sky-500/10 text-white border border-sky-500/30 shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)]'
                  : 'text-slate-300 hover:text-white hover:bg-white/[0.04]'
              }`}
            >
              {currentTab === 'startup' && (
                <span className="absolute left-0 top-1.5 bottom-1.5 w-[2px] bg-cyan-400 rounded-r" />
              )}
              <div className="flex items-center gap-2">
                <Rocket className="w-4 h-4 text-slate-400" />
                <span>{lang === 'vi' ? 'Ứng dụng khởi động' : 'Startup Apps'}</span>
              </div>
            </button>

            {/* Settings & Recovery */}
            <button
              onClick={() => onTabChange('settings')}
              className={`relative w-full flex items-center justify-between px-2.5 py-2 rounded-lg text-xs font-semibold transition-all duration-150 active:scale-[0.985] ${
                currentTab === 'settings'
                  ? 'bg-sky-500/10 text-white border border-sky-500/30 shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)]'
                  : 'text-slate-300 hover:text-white hover:bg-white/[0.04]'
              }`}
            >
              {currentTab === 'settings' && (
                <span className="absolute left-0 top-1.5 bottom-1.5 w-[2px] bg-cyan-400 rounded-r" />
              )}
              <div className="flex items-center gap-2">
                <Settings className="w-4 h-4 text-slate-400" />
                <span>{lang === 'vi' ? 'Cài đặt & Khôi phục' : 'Settings & Recovery'}</span>
              </div>
            </button>
          </div>
        </nav>
      </div>

      {/* Footer: Segmented Pill VI | EN công tắc 2 nấc có nền tối #111622 nhận diện trong 1 giây */}
      <div className="p-3.5 border-t border-white/[0.06] flex items-center justify-between gap-2 bg-[#080B10]">
        <div className="flex items-center gap-1.5 text-[11px] text-slate-400 font-medium">
          <Globe className="w-3.5 h-3.5 text-sky-400/80" />
          <span>{lang === 'vi' ? 'Ngôn ngữ' : 'Language'}</span>
        </div>

        {/* Segmented Pill công tắc 2 nấc */}
        <div className="flex items-center p-0.5 rounded-lg bg-[#111622] border border-white/[0.10]">
          <button
            onClick={() => {
              if (lang !== 'vi') onToggleLang();
            }}
            className={`px-2.5 py-1 rounded-md text-[11px] font-semibold transition-all duration-150 ${
              lang === 'vi'
                ? 'bg-sky-500/20 text-sky-300 border border-sky-400/30 shadow-xs'
                : 'text-slate-400 hover:text-slate-200 border border-transparent'
            }`}
          >
            VI
          </button>
          <button
            onClick={() => {
              if (lang !== 'en') onToggleLang();
            }}
            className={`px-2.5 py-1 rounded-md text-[11px] font-semibold transition-all duration-150 ${
              lang === 'en'
                ? 'bg-sky-500/20 text-sky-300 border border-sky-400/30 shadow-xs'
                : 'text-slate-400 hover:text-slate-200 border border-transparent'
            }`}
          >
            EN
          </button>
        </div>
      </div>
    </aside>
  );
};

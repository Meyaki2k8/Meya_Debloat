import React from 'react';
import { SlidersHorizontal, Trash2, Rocket, History } from 'lucide-react';
import type { NavigationTab, Language } from '../../types';

interface FloatingDockProps {
  currentTab: NavigationTab;
  onTabChange: (tab: NavigationTab) => void;
  lang: Language;
}

interface DockItemConfig {
  id: NavigationTab;
  labelVi: string;
  labelEn: string;
  tooltipVi: string;
  tooltipEn: string;
  icon: React.ComponentType<{ className?: string }>;
}

const DOCK_ITEMS: DockItemConfig[] = [
  {
    id: 'debloat',
    labelVi: 'Dọn dẹp hệ thống',
    labelEn: 'System Debloat',
    tooltipVi: 'Tinh gọn Windows & Gỡ Bloatware',
    tooltipEn: 'Optimize Windows & Remove Bloatware',
    icon: SlidersHorizontal,
  },
  {
    id: 'cleaner',
    labelVi: 'Dọn rác',
    labelEn: 'Cleaner',
    tooltipVi: 'Dọn rác & Giải phóng bộ nhớ đệm',
    tooltipEn: 'Clean Temporary Files & App Cache',
    icon: Trash2,
  },
  {
    id: 'startup',
    labelVi: 'Khởi động',
    labelEn: 'Startup',
    tooltipVi: 'Quản lý ứng dụng khởi động cùng máy',
    tooltipEn: 'Manage Windows Startup Applications',
    icon: Rocket,
  },
  {
    id: 'restore',
    labelVi: 'Khôi phục',
    labelEn: 'Restore',
    tooltipVi: 'Điểm khôi phục Windows & Sửa lỗi nhanh',
    tooltipEn: 'Windows Restore Points & Quick Repair',
    icon: History,
  },
];

export const FloatingDock: React.FC<FloatingDockProps> = ({
  currentTab,
  onTabChange,
  lang,
}) => {
  return (
    <div className="fixed bottom-5 left-1/2 -translate-x-1/2 z-40">
      {/* Ambient Cyan/Blue Glow behind the Dock (8%-10% opacity) */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute -inset-x-10 -inset-y-3 rounded-full dock-ambient-glow blur-xl"
      />

      {/* Frosted iOS/macOS Glass Dock */}
      <nav
        aria-label={lang === 'vi' ? 'Điều hướng chính' : 'Primary Navigation'}
        className="relative flex items-center gap-1.5 bg-[#0C1018]/75 backdrop-blur-2xl border border-white/10 rounded-2xl px-2.5 py-2 shadow-[inset_0_1px_0_rgba(255,255,255,0.12),0_20px_50px_rgba(0,0,0,0.65)]"
      >
        {DOCK_ITEMS.map((item) => {
          const Icon = item.icon;
          const isActive = currentTab === item.id;
          const label = lang === 'vi' ? item.labelVi : item.labelEn;
          const tooltip = lang === 'vi' ? item.tooltipVi : item.tooltipEn;

          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onTabChange(item.id)}
              aria-current={isActive ? 'page' : undefined}
              className={`group relative flex items-center gap-2 px-3.5 pt-2 pb-2.5 rounded-xl text-xs font-medium whitespace-nowrap transition-all duration-200 hover:scale-105 active:scale-98 ${
                isActive
                  ? 'bg-white/10 text-white'
                  : 'text-slate-400 hover:text-white hover:bg-white/6'
              }`}
            >
              {/* Glass Tooltip on Hover */}
              <span className="pointer-events-none absolute bottom-full left-1/2 -translate-x-1/2 mb-3 px-2.5 py-1 rounded-lg bg-[#0C1018]/90 backdrop-blur-xl border border-white/10 text-[11px] font-medium text-slate-200 whitespace-nowrap opacity-0 translate-y-1 group-hover:opacity-100 group-hover:translate-y-0 transition-all duration-200 shadow-[0_10px_28px_rgba(0,0,0,0.55)]">
                {tooltip}
              </span>

              <Icon
                className={`w-4 h-4 shrink-0 transition-transform duration-200 group-hover:scale-110 ${
                  isActive ? 'text-white' : 'text-slate-400 group-hover:text-slate-200'
                }`}
              />
              <span>{label}</span>

              {/* Active sky-400 indicator dot at bottom edge */}
              {isActive && (
                <span className="absolute bottom-1 left-1/2 -translate-x-1/2 w-1.5 h-1 rounded-full bg-sky-400" />
              )}
            </button>
          );
        })}
      </nav>
    </div>
  );
};

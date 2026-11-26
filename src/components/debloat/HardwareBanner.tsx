import React from 'react';
import { Cpu, HardDrive, Laptop, Monitor, Sparkles, CheckCircle2 } from 'lucide-react';
import type { SystemInfo, Language } from '../../types';

interface HardwareBannerProps {
  systemInfo: SystemInfo | null;
  lang: Language;
  onApplyRecommended: () => void;
  isRecommendedActive: boolean;
}

export const HardwareBanner: React.FC<HardwareBannerProps> = ({
  systemInfo,
  lang,
  onApplyRecommended,
  isRecommendedActive,
}) => {
  if (!systemInfo) {
    return (
      <div className="bg-[#0E121B] border border-white/[0.06] rounded-2xl p-5 animate-pulse">
        <div className="h-4 bg-[#121723] rounded w-1/3 mb-3"></div>
        <div className="h-3 bg-[#121723] rounded w-2/3"></div>
      </div>
    );
  }

  const isLaptop = systemInfo.chassis_type.toLowerCase().includes('laptop');

  return (
    <div className="relative overflow-hidden bg-[#0E121B] border border-white/[0.06] rounded-2xl p-5 shadow-sm">
      <div className="relative z-10 flex flex-col lg:flex-row lg:items-center justify-between gap-5">
        {/* Hardware specifications */}
        <div className="space-y-2.5">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-[11px] font-semibold uppercase tracking-wider text-slate-400">
              {lang === 'vi' ? 'Hệ thống đã nhận diện' : 'Detected System'}
            </span>
            <span className="inline-flex items-center px-2 py-0.5 rounded text-[11px] font-semibold bg-[#121723] text-slate-200 border border-white/[0.08]">
              {systemInfo.edition} ({systemInfo.display_version})
            </span>
            <span className="text-[11px] font-mono text-slate-500">
              Build {systemInfo.full_build}
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2.5 text-xs text-slate-300">
            <div className="flex items-center gap-2 bg-[#121723] px-3 py-1.5 rounded-lg border border-white/[0.06]">
              {isLaptop ? (
                <Laptop className="w-3.5 h-3.5 text-slate-400" />
              ) : (
                <Monitor className="w-3.5 h-3.5 text-slate-400" />
              )}
              <span className="font-medium text-slate-200">
                {isLaptop ? (lang === 'vi' ? 'Máy tính xách tay (Laptop)' : 'Laptop') : (lang === 'vi' ? 'Máy tính để bàn (Desktop)' : 'Desktop')}
              </span>
            </div>

            <div className="flex items-center gap-2 bg-[#121723] px-3 py-1.5 rounded-lg border border-white/[0.06]">
              <Cpu className="w-3.5 h-3.5 text-emerald-400/80" />
              <span className="font-medium text-slate-200">{systemInfo.ram_gb} GB RAM</span>
            </div>

            <div className="flex items-center gap-2 bg-[#121723] px-3 py-1.5 rounded-lg border border-white/[0.06]">
              <HardDrive className="w-3.5 h-3.5 text-sky-400/80" />
              <span className="font-medium text-slate-200">
                {lang === 'vi' ? `Ổ chính: ${systemInfo.drive_type}` : `Main: ${systemInfo.drive_type}`}
              </span>
            </div>
          </div>

          {/* Explanation from backend */}
          <p className="text-xs text-slate-400 leading-relaxed max-w-3xl">
            {lang === 'vi'
              ? systemInfo.recommended_preset.explanation_vi
              : systemInfo.recommended_preset.explanation_en}
          </p>
        </div>

        {/* Quick Action Button */}
        <div className="shrink-0 flex items-center">
          <button
            onClick={onApplyRecommended}
            className={`w-full sm:w-auto inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-xl text-xs sm:text-sm font-semibold transition-all duration-150 active:scale-[0.985] ${
              isRecommendedActive
                ? 'bg-emerald-500/10 text-emerald-400/90 border border-emerald-500/25 shadow-xs'
                : 'bg-white/[0.08] hover:bg-white/[0.12] text-white border border-white/[0.10]'
            }`}
          >
            {isRecommendedActive ? (
              <>
                <CheckCircle2 className="w-4 h-4 text-emerald-400/90" />
                <span>{lang === 'vi' ? 'Đã áp dụng đề xuất' : 'Recommended Active'}</span>
              </>
            ) : (
              <>
                <Sparkles className="w-4 h-4 text-sky-400" />
                <span>{lang === 'vi' ? 'Áp dụng đề xuất theo máy' : 'Apply Hardware Preset'}</span>
              </>
            )}
          </button>
        </div>
      </div>
    </div>
  );
};

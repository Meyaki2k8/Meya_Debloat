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
      <div className="h-11 rounded-xl bg-white/4 border border-white/6 animate-pulse px-4 flex items-center">
        <div className="h-3 bg-white/8 rounded w-1/2" />
      </div>
    );
  }

  const isLaptop = systemInfo.chassis_type.toLowerCase().includes('laptop');
  const explanation =
    lang === 'vi'
      ? systemInfo.recommended_preset.explanation_vi
      : systemInfo.recommended_preset.explanation_en;

  return (
    <div
      title={explanation}
      className="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 rounded-xl bg-white/4 backdrop-blur-md border border-white/8 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]"
    >
      {/* Slim 1-Row System Specs */}
      <div className="flex flex-wrap items-center gap-3 text-xs text-slate-300">
        <div className="flex items-center gap-1.5 text-slate-200 font-medium">
          {isLaptop ? (
            <Laptop className="w-3.5 h-3.5 text-slate-400" />
          ) : (
            <Monitor className="w-3.5 h-3.5 text-slate-400" />
          )}
          <span>{isLaptop ? 'Laptop' : 'Desktop'}</span>
        </div>

        <span className="w-px h-3.5 bg-white/10" aria-hidden="true" />

        <div className="flex items-center gap-1.5 text-slate-200 font-medium">
          <Cpu className="w-3.5 h-3.5 text-emerald-400/80" />
          <span>{systemInfo.ram_gb} GB RAM</span>
        </div>

        <span className="w-px h-3.5 bg-white/10" aria-hidden="true" />

        <div className="flex items-center gap-1.5 text-slate-200 font-medium">
          <HardDrive className="w-3.5 h-3.5 text-sky-400/80" />
          <span>{systemInfo.drive_type}</span>
        </div>

        <span className="w-px h-3.5 bg-white/10" aria-hidden="true" />

        <div className="flex items-center gap-2">
          <span className="text-slate-200 font-medium">
            {systemInfo.edition} ({systemInfo.display_version})
          </span>
          <span className="text-[11px] font-mono text-slate-500">
            Build {systemInfo.full_build}
          </span>
        </div>
      </div>

      {/* Compact Recommendation Status / Trigger */}
      <button
        type="button"
        onClick={onApplyRecommended}
        title={explanation}
        className={`inline-flex items-center gap-1.5 px-3 py-1 rounded-lg text-xs font-medium whitespace-nowrap transition-all duration-150 active:scale-98 ${
          isRecommendedActive
            ? 'bg-emerald-500/10 text-emerald-300 border border-emerald-500/25'
            : 'bg-white/6 hover:bg-white/10 text-slate-200 hover:text-white border border-white/10'
        }`}
      >
        {isRecommendedActive ? (
          <>
            <CheckCircle2 className="w-3.5 h-3.5 text-emerald-400" />
            <span>{lang === 'vi' ? 'Đã áp dụng đề xuất' : 'Recommended Active'}</span>
          </>
        ) : (
          <>
            <Sparkles className="w-3.5 h-3.5 text-sky-400" />
            <span>{lang === 'vi' ? 'Áp dụng đề xuất theo máy' : 'Apply Hardware Preset'}</span>
          </>
        )}
      </button>
    </div>
  );
};

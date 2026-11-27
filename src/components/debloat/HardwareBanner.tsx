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
      <div className="h-11 rounded-xl bg-white/3 border border-white/7 animate-pulse px-4 flex items-center">
        <div className="h-3 bg-white/8 rounded w-1/2" />
      </div>
    );
  }

  const isLaptop = systemInfo.chassis_type.toLowerCase().includes('laptop');
  const osLabel = systemInfo.product_name
    .toLowerCase()
    .includes(systemInfo.edition.toLowerCase())
    ? systemInfo.product_name
    : `${systemInfo.product_name} ${systemInfo.edition}`;
  const explanation =
    lang === 'vi'
      ? systemInfo.recommended_preset.explanation_vi
      : systemInfo.recommended_preset.explanation_en;

  return (
    <div
      title={explanation}
      className="flex flex-wrap items-center justify-between gap-3 px-4 py-2.5 rounded-xl bg-[#111216]/90 backdrop-blur-md border border-white/7 shadow-[inset_0_1px_0_rgba(255,255,255,0.04)]"
    >
      {/* Slim 1-Row System Specs (monochrome restraint) */}
      <div className="flex flex-wrap items-center gap-3 text-xs text-zinc-300">
        <div className="flex items-center gap-1.5 text-zinc-200 font-medium">
          {isLaptop ? (
            <Laptop className="w-3.5 h-3.5 text-zinc-400" />
          ) : (
            <Monitor className="w-3.5 h-3.5 text-zinc-400" />
          )}
          <span>{isLaptop ? 'Laptop' : 'Desktop'}</span>
        </div>

        <span className="w-px h-3.5 bg-white/10" aria-hidden="true" />

        <div className="flex items-center gap-1.5 text-zinc-200 font-medium">
          <Cpu className="w-3.5 h-3.5 text-zinc-400" />
          <span>{systemInfo.ram_gb} GB RAM</span>
        </div>

        <span className="w-px h-3.5 bg-white/10" aria-hidden="true" />

        <div className="flex items-center gap-1.5 text-zinc-200 font-medium">
          <HardDrive className="w-3.5 h-3.5 text-zinc-400" />
          <span>{systemInfo.drive_type}</span>
        </div>

        <span className="w-px h-3.5 bg-white/10" aria-hidden="true" />

        <span className="text-zinc-200 font-medium">
          {osLabel} ({systemInfo.display_version})
        </span>
      </div>

      {/* Compact Recommendation Status / Trigger */}
      <button
        type="button"
        onClick={onApplyRecommended}
        title={explanation}
        className={`inline-flex items-center gap-1.5 px-3 py-1 rounded-lg text-xs font-medium whitespace-nowrap cursor-pointer motion-interactive active:scale-98 ${
          isRecommendedActive
            ? 'bg-white/10 text-white border border-white/18'
            : 'bg-white/5 hover:bg-white/9 text-zinc-200 hover:text-white border border-white/8 hover:border-white/14'
        }`}
      >
        {isRecommendedActive ? (
          <>
            <CheckCircle2 className="w-3.5 h-3.5 text-white" />
            <span>{lang === 'vi' ? 'Đã áp dụng đề xuất' : 'Recommended Active'}</span>
          </>
        ) : (
          <>
            <Sparkles className="w-3.5 h-3.5 text-zinc-400" />
            <span>{lang === 'vi' ? 'Áp dụng đề xuất theo máy' : 'Apply Hardware Preset'}</span>
          </>
        )}
      </button>
    </div>
  );
};

import React from 'react';
import { Package, Bot, Cpu, Sliders, Layers, ChevronDown, ChevronUp, ExternalLink } from 'lucide-react';
import type { DebloatModule, SafetyLevel, Language } from '../../types';

interface ModuleCardProps {
  module: DebloatModule;
  selectedIds: Set<string>;
  onToggleItem: (id: string) => void;
  onToggleAllInModule: (module: DebloatModule) => void;
  onOpenAppxSelector?: () => void;
  lang: Language;
  searchFilter?: string;
}

export const ModuleCard: React.FC<ModuleCardProps> = ({
  module,
  selectedIds,
  onToggleItem,
  onToggleAllInModule,
  onOpenAppxSelector,
  lang,
  searchFilter = '',
}) => {
  const [expanded, setExpanded] = React.useState(true);

  const renderIcon = () => {
    switch (module.icon) {
      case 'Package':
        return <Package className="w-4 h-4 text-sky-400" />;
      case 'Layers':
        return <Layers className="w-4 h-4 text-sky-400" />;
      case 'Bot':
        return <Bot className="w-4 h-4 text-sky-400" />;
      case 'Cpu':
        return <Cpu className="w-4 h-4 text-sky-400" />;
      case 'Sliders':
        return <Sliders className="w-4 h-4 text-sky-400" />;
      default:
        return <Package className="w-4 h-4 text-sky-400" />;
    }
  };

  const renderMicroBadge = (level: SafetyLevel) => {
    switch (level) {
      case 'Recommended':
        return (
          <div className="flex items-center gap-1.5 text-[11px] text-slate-400">
            <span className="w-1.5 h-1.5 rounded-full bg-emerald-400 shrink-0" />
            <span>{lang === 'vi' ? 'Khuyên dùng' : 'Recommended'}</span>
          </div>
        );
      case 'Safe':
        return (
          <div className="flex items-center gap-1.5 text-[11px] text-slate-400">
            <span className="w-1.5 h-1.5 rounded-full bg-sky-400 shrink-0" />
            <span>{lang === 'vi' ? 'An toàn' : 'Safe'}</span>
          </div>
        );
      case 'Optional':
        return (
          <div className="flex items-center gap-1.5 text-[11px] text-slate-400">
            <span className="w-1.5 h-1.5 rounded-full bg-amber-400 shrink-0" />
            <span>{lang === 'vi' ? 'Tùy chọn' : 'Optional'}</span>
          </div>
        );
    }
  };

  const filteredItems = module.items.filter((item) => {
    if (!searchFilter.trim()) return true;
    const q = searchFilter.toLowerCase();
    return (
      item.name_vi.toLowerCase().includes(q) ||
      item.name_en.toLowerCase().includes(q) ||
      item.description_vi.toLowerCase().includes(q) ||
      item.description_en.toLowerCase().includes(q)
    );
  });

  if (filteredItems.length === 0 && searchFilter.trim() !== '') {
    return null;
  }

  const selectedCount = module.items.filter((item) => selectedIds.has(item.id)).length;
  const allSelected = selectedCount === module.items.length && module.items.length > 0;

  return (
    <div className="bg-[#0E121B] border border-white/[0.06] rounded-2xl overflow-hidden shadow-sm transition-all duration-150">
      {/* Module Header */}
      <div className="p-4 sm:p-5 flex flex-col sm:flex-row sm:items-center justify-between gap-3 border-b border-white/[0.06] bg-[#0E121B]">
        <div className="flex items-center gap-3">
          <div className="w-8 h-8 rounded-lg bg-sky-500/10 border border-sky-500/20 flex items-center justify-center shrink-0">
            {renderIcon()}
          </div>
          <div>
            <div className="flex items-center gap-2">
              <h2 className="text-sm font-semibold text-slate-100">
                {lang === 'vi' ? module.name_vi : module.name_en}
              </h2>
              <span className="text-[10px] px-1.5 py-0.5 rounded bg-white/[0.06] text-slate-300 font-mono border border-white/[0.08]">
                {selectedCount}/{module.items.length}
              </span>
            </div>
            <p className="text-[11px] text-slate-400 mt-0.5 line-clamp-1 max-w-2xl">
              {lang === 'vi' ? module.description_vi : module.description_en}
            </p>
          </div>
        </div>

        {/* Quick controls: gap-2.5 giữa các nút ở tiêu đề Module */}
        <div className="flex items-center justify-end gap-2.5 self-end sm:self-center shrink-0">
          {module.id === 'module_appx' && onOpenAppxSelector && (
            <button
              onClick={onOpenAppxSelector}
              className="inline-flex items-center gap-1.5 text-[11px] font-medium px-2.5 py-1.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.09] text-slate-300 hover:text-white border border-white/[0.08] transition-all active:scale-[0.98]"
              title={lang === 'vi' ? 'Mở danh sách UWP chi tiết để chọn' : 'Open detailed UWP selector'}
            >
              <span>{lang === 'vi' ? 'Chọn lọc AppX' : 'AppX Selector'}</span>
              <ExternalLink className="w-3 h-3 text-sky-400" />
            </button>
          )}

          <button
            onClick={() => onToggleAllInModule(module)}
            className="text-[11px] font-medium px-2.5 py-1.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.09] text-slate-300 hover:text-white border border-white/[0.08] transition-all active:scale-[0.98]"
          >
            {allSelected
              ? lang === 'vi'
                ? 'Bỏ chọn hết'
                : 'Deselect All'
              : lang === 'vi'
                ? 'Chọn tất cả'
                : 'Select All'}
          </button>
          <button
            onClick={() => setExpanded(!expanded)}
            className="p-1.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.09] text-slate-400 hover:text-slate-200 border border-white/[0.08] transition-all active:scale-[0.98]"
            title={expanded ? 'Thu gọn' : 'Mở rộng'}
          >
            {expanded ? <ChevronUp className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />}
          </button>
        </div>
      </div>

      {/* 2-Column Grid Layout for Items: gap-3.5 giữa các thẻ, p-4 bên trong mỗi thẻ */}
      {expanded && (
        <div className="p-4 sm:p-5 grid grid-cols-1 md:grid-cols-2 gap-3.5">
          {filteredItems.map((item) => {
            const isSelected = selectedIds.has(item.id);
            return (
              <div
                key={item.id}
                onClick={() => onToggleItem(item.id)}
                className={`p-4 rounded-xl border transition-all duration-150 cursor-pointer flex flex-col justify-between gap-3 select-none active:scale-[0.985] shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)] ${
                  isSelected
                    ? 'bg-[#121723] bg-sky-500/[0.04] border-sky-400/25'
                    : 'bg-[#121723] hover:bg-[#161D2C] border-white/[0.06] hover:border-white/[0.12]'
                }`}
              >
                <div className="space-y-2">
                  <div className="flex items-start justify-between gap-4">
                    <span className="text-[13.5px] font-semibold text-slate-100 leading-snug">
                      {lang === 'vi' ? item.name_vi : item.name_en}
                    </span>
                    {/* Toggle Switch */}
                    <div className="shrink-0 pt-0.5" onClick={(e) => e.stopPropagation()}>
                      <button
                        type="button"
                        role="switch"
                        aria-checked={isSelected}
                        onClick={() => onToggleItem(item.id)}
                        className={`relative inline-flex h-5 w-9 items-center rounded-full transition-colors duration-200 focus:outline-none ${
                          isSelected
                            ? 'bg-[#0284C7]'
                            : 'bg-[#1D2433] border border-white/[0.08]'
                        }`}
                      >
                        <span
                          className={`inline-block h-3.5 w-3.5 transform rounded-full transition-all duration-200 ${
                            isSelected
                              ? 'translate-x-4.5 bg-[#F8FAFC] shadow-xs'
                              : 'translate-x-0.5 bg-[#7B869C]'
                          }`}
                        />
                      </button>
                    </div>
                  </div>

                  <p className="text-[12px] text-slate-400 leading-relaxed">
                    {lang === 'vi' ? item.description_vi : item.description_en}
                  </p>
                </div>

                {/* Footer thẻ: Micro-badge tối giản chấm tròn 6px + chữ 11px màu trung tính */}
                <div className="flex items-center justify-between pt-2 border-t border-white/[0.05]">
                  {renderMicroBadge(item.safety_level)}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};

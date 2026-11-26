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
    <section className="space-y-3.5">
      {/* Open Section Header (no heavy nested outer frame) */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pb-2.5 border-b border-white/6">
        <div className="flex items-center gap-3 min-w-0">
          <div className="w-8 h-8 rounded-lg bg-white/5 border border-white/8 flex items-center justify-center shrink-0">
            {renderIcon()}
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h2 className="text-sm font-semibold text-white tracking-tight">
                {lang === 'vi' ? module.name_vi : module.name_en}
              </h2>
              <span className="text-[11px] px-1.5 py-0.5 rounded-md bg-white/5 text-slate-300 font-mono border border-white/8">
                {selectedCount}/{module.items.length}
              </span>
            </div>
            <p className="text-xs text-slate-400 mt-0.5 line-clamp-1">
              {lang === 'vi' ? module.description_vi : module.description_en}
            </p>
          </div>
        </div>

        {/* Quick Section Controls */}
        <div className="flex items-center justify-end gap-2 self-end sm:self-center shrink-0">
          {module.id === 'module_appx' && onOpenAppxSelector && (
            <button
              type="button"
              onClick={onOpenAppxSelector}
              className="inline-flex items-center gap-1.5 text-[11px] font-medium px-2.5 py-1.5 rounded-lg bg-white/4 hover:bg-white/8 text-slate-300 hover:text-white border border-white/8 transition-all duration-150 active:scale-98"
              title={
                lang === 'vi'
                  ? 'Mở danh sách UWP chi tiết để chọn'
                  : 'Open detailed UWP selector'
              }
            >
              <span>{lang === 'vi' ? 'Chọn lọc AppX' : 'AppX Selector'}</span>
              <ExternalLink className="w-3 h-3 text-sky-400" />
            </button>
          )}

          <button
            type="button"
            onClick={() => onToggleAllInModule(module)}
            className="text-[11px] font-medium px-2.5 py-1.5 rounded-lg bg-white/4 hover:bg-white/8 text-slate-300 hover:text-white border border-white/8 transition-all duration-150 active:scale-98"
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
            type="button"
            onClick={() => setExpanded(!expanded)}
            className="p-1.5 rounded-lg bg-white/4 hover:bg-white/8 text-slate-400 hover:text-slate-200 border border-white/8 transition-all duration-150 active:scale-98"
            title={
              expanded
                ? lang === 'vi'
                  ? 'Thu gọn'
                  : 'Collapse'
                : lang === 'vi'
                  ? 'Mở rộng'
                  : 'Expand'
            }
          >
            {expanded ? (
              <ChevronUp className="w-3.5 h-3.5" />
            ) : (
              <ChevronDown className="w-3.5 h-3.5" />
            )}
          </button>
        </div>
      </div>

      {/* Full-Fluid Auto-Fill Glass Card Grid */}
      {expanded && (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(330px,1fr))] gap-3.5">
          {filteredItems.map((item) => {
            const isSelected = selectedIds.has(item.id);
            return (
              <div
                key={item.id}
                onClick={() => onToggleItem(item.id)}
                className={`p-4 rounded-xl border transition-all duration-150 cursor-pointer flex flex-col justify-between gap-3 select-none active:scale-98 ${
                  isSelected
                    ? 'bg-white/6 hover:bg-white/8 border-white/14 shadow-[inset_0_1px_0_rgba(255,255,255,0.1)]'
                    : 'bg-white/3 hover:bg-white/5 border-white/6 hover:border-white/12 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]'
                }`}
              >
                <div className="space-y-2">
                  <div className="flex items-start justify-between gap-4">
                    <span className="text-[13.5px] font-semibold text-slate-100 leading-snug">
                      {lang === 'vi' ? item.name_vi : item.name_en}
                    </span>

                    {/* iOS Toggle Switch (w-9 h-5) */}
                    <div className="shrink-0 pt-0.5" onClick={(e) => e.stopPropagation()}>
                      <button
                        type="button"
                        role="switch"
                        aria-checked={isSelected}
                        onClick={() => onToggleItem(item.id)}
                        className={`relative inline-flex h-5 w-9 items-center rounded-full border transition-colors duration-200 focus:outline-none ${
                          isSelected
                            ? 'bg-sky-500/80 border-sky-400/30'
                            : 'bg-white/10 border-white/8'
                        }`}
                      >
                        <span
                          className={`inline-block h-3.5 w-3.5 transform rounded-full transition-all duration-200 ${
                            isSelected
                              ? 'translate-x-4.5 bg-white shadow-xs'
                              : 'translate-x-0.5 bg-white/70'
                          }`}
                        />
                      </button>
                    </div>
                  </div>

                  <p className="text-xs text-slate-400 leading-relaxed">
                    {lang === 'vi' ? item.description_vi : item.description_en}
                  </p>
                </div>

                {/* Micro-badge footer */}
                <div className="flex items-center justify-between pt-2 border-t border-white/5">
                  {renderMicroBadge(item.safety_level)}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
};

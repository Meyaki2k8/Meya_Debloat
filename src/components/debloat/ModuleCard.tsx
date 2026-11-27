import React, { useMemo } from 'react';
import { Package, Bot, Cpu, Sliders, Layers, Wrench, ChevronDown } from 'lucide-react';
import { ToggleSwitch } from '../ui/ToggleSwitch';
import type {
  DebloatItem,
  DebloatModule,
  SafetyLevel,
  Language,
  OsFamily,
  OsTarget,
} from '../../types';

const SAFETY_PRIORITY: Record<SafetyLevel, number> = {
  Recommended: 0,
  Safe: 1,
  Optional: 2,
};

const getItemSortTier = (item: DebloatItem, currentOsFamily: OsFamily): number => {
  const isCompatible = item.os_target === 'all' || item.os_target === currentOsFamily;
  if (!isCompatible) {
    return 30 + (item.default_enabled ? 0 : 10) + (SAFETY_PRIORITY[item.safety_level] ?? 2);
  }
  if (item.default_enabled) {
    return SAFETY_PRIORITY[item.safety_level] ?? 2;
  }
  return 10 + (SAFETY_PRIORITY[item.safety_level] ?? 2);
};

interface ModuleCardProps {
  module: DebloatModule;
  selectedIds: Set<string>;
  onToggleItem: (id: string) => void;
  onToggleAllInModule: (module: DebloatModule) => void;
  currentOsFamily: OsFamily;
  lang: Language;
  searchFilter?: string;
}

export const ModuleCard: React.FC<ModuleCardProps> = ({
  module,
  selectedIds,
  onToggleItem,
  onToggleAllInModule,
  currentOsFamily,
  lang,
  searchFilter = '',
}) => {
  const [expanded, setExpanded] = React.useState(true);
  const [hasToggledExpand, setHasToggledExpand] = React.useState(false);

  const renderIcon = () => {
    const cls = 'w-4 h-4 text-zinc-400';
    switch (module.icon) {
      case 'Package':
        return <Package className={cls} />;
      case 'Layers':
        return <Layers className={cls} />;
      case 'Bot':
        return <Bot className={cls} />;
      case 'Cpu':
        return <Cpu className={cls} />;
      case 'Wrench':
        return <Wrench className={cls} />;
      case 'Sliders':
        return <Sliders className={cls} />;
      default:
        return <Package className={cls} />;
    }
  };

  const renderMicroBadge = (level: SafetyLevel) => {
    switch (level) {
      case 'Recommended':
        return (
          <div className="flex items-center gap-1.5 text-[11px] text-zinc-400">
            <span className="w-1.5 h-1.5 rounded-full bg-zinc-200 shrink-0" />
            <span>{lang === 'vi' ? 'Khuyên dùng' : 'Recommended'}</span>
          </div>
        );
      case 'Safe':
        return (
          <div className="flex items-center gap-1.5 text-[11px] text-zinc-400">
            <span className="w-1.5 h-1.5 rounded-full bg-zinc-400 shrink-0" />
            <span>{lang === 'vi' ? 'An toàn' : 'Safe'}</span>
          </div>
        );
      case 'Optional':
        return (
          <div className="flex items-center gap-1.5 text-[11px] text-zinc-400">
            <span className="w-1.5 h-1.5 rounded-full bg-zinc-600 shrink-0" />
            <span>{lang === 'vi' ? 'Tùy chọn' : 'Optional'}</span>
          </div>
        );
    }
  };

  const renderOsBadge = (osTarget: OsTarget) => {
    if (osTarget === 'all') {
      return (
        <span className="text-[11px] font-mono text-zinc-500 shrink-0">
          Win 10 / 11
        </span>
      );
    }
    const label = osTarget === 'win10' ? 'Win 10' : 'Win 11';
    return (
      <span className="text-[11px] font-mono px-2 py-0.5 rounded-md bg-white/5 border border-white/10 text-zinc-400 shrink-0">
        {label}
      </span>
    );
  };

  const sortedItems = useMemo(
    () =>
      [...module.items].sort(
        (a, b) =>
          getItemSortTier(a, currentOsFamily) - getItemSortTier(b, currentOsFamily)
      ),
    [module.items, currentOsFamily]
  );

  const filteredItems = sortedItems.filter((item) => {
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

  const compatibleItems = module.items.filter(
    (item) => item.os_target === 'all' || item.os_target === currentOsFamily
  );
  const compatibleCount = compatibleItems.length;
  const hasCompatibleItems = compatibleCount > 0;
  const selectedCount = compatibleItems.filter((item) => selectedIds.has(item.id)).length;
  const allSelected = hasCompatibleItems && selectedCount === compatibleCount;

  return (
    <section className="space-y-3.5">
      {/* Open Section Header */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pb-2.5 border-b border-white/7">
        <div className="flex items-center gap-3 min-w-0">
          <div className="w-8 h-8 rounded-lg bg-white/4 border border-white/8 flex items-center justify-center shrink-0">
            {renderIcon()}
          </div>
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <h2 className="text-sm font-semibold text-white tracking-tight">
                {lang === 'vi' ? module.name_vi : module.name_en}
              </h2>
              <span className="text-[11px] px-1.5 py-0.5 rounded-md bg-white/5 text-zinc-300 font-mono border border-white/8">
                {selectedCount}/{compatibleCount}
              </span>
            </div>
            <p className="text-xs text-zinc-400 mt-0.5 line-clamp-1">
              {lang === 'vi' ? module.description_vi : module.description_en}
            </p>
          </div>
        </div>

        {/* Quick Section Controls */}
        <div className="flex items-center justify-end gap-2 self-end sm:self-center shrink-0">
          <button
            type="button"
            disabled={!hasCompatibleItems}
            onClick={() => {
              if (hasCompatibleItems) {
                onToggleAllInModule(module);
              }
            }}
            className={`text-[11px] font-medium px-2.5 py-1.5 rounded-lg border motion-interactive ${
              !hasCompatibleItems
                ? 'bg-white/3 text-zinc-600 border-white/6 cursor-not-allowed'
                : 'bg-white/5 hover:bg-white/9 text-zinc-300 hover:text-white border-white/8 hover:border-white/14 cursor-pointer active:scale-98'
            }`}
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
            onClick={() => {
              setHasToggledExpand(true);
              setExpanded((prev) => !prev);
            }}
            className="p-1.5 rounded-lg bg-white/5 hover:bg-white/9 text-zinc-400 hover:text-white border border-white/8 hover:border-white/14 cursor-pointer motion-interactive active:scale-98"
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
            <ChevronDown
              className={`w-3.5 h-3.5 motion-interactive ${
                expanded ? 'rotate-180' : 'rotate-0'
              }`}
            />
          </button>
        </div>
      </div>

      {/* Full-Fluid Auto-Fill Obsidian Card Grid */}
      {expanded && (
        <div
          className={`grid grid-cols-[repeat(auto-fill,minmax(330px,1fr))] gap-3.5 ${
            hasToggledExpand ? 'animate-panel-slide-up' : ''
          }`}
        >
          {filteredItems.map((item) => {
            const isCompatible =
              item.os_target === 'all' || item.os_target === currentOsFamily;
            const isSelected = isCompatible && selectedIds.has(item.id);
            const incompatibleNote =
              item.os_target === 'win10'
                ? lang === 'vi'
                  ? 'Chỉ hỗ trợ Windows 10'
                  : 'Windows 10 Only'
                : lang === 'vi'
                  ? 'Chỉ hỗ trợ Windows 11'
                  : 'Windows 11 Only';

            return (
              <div
                key={item.id}
                aria-disabled={!isCompatible}
                title={!isCompatible ? incompatibleNote : undefined}
                onClick={() => {
                  if (isCompatible) {
                    onToggleItem(item.id);
                  }
                }}
                className={`p-4 rounded-xl border motion-interactive flex flex-col justify-between gap-3 select-none ${
                  !isCompatible
                    ? 'opacity-55 cursor-not-allowed bg-white/3 border-white/7 shadow-[inset_0_1px_0_rgba(255,255,255,0.02)]'
                    : isSelected
                      ? 'cursor-pointer active:scale-98 bg-[#111216]/90 hover:bg-[#16181D]/90 border-white/14 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)]'
                      : 'cursor-pointer active:scale-98 bg-white/3 hover:bg-white/5 border-white/7 hover:border-white/14 shadow-[inset_0_1px_0_rgba(255,255,255,0.03)]'
                }`}
              >
                <div className="space-y-2">
                  <div className="flex items-start justify-between gap-4">
                    <span className="text-[13.5px] font-semibold text-zinc-100 leading-snug">
                      {lang === 'vi' ? item.name_vi : item.name_en}
                    </span>

                    <div className="shrink-0 pt-0.5">
                      <ToggleSwitch
                        checked={isSelected}
                        disabled={!isCompatible}
                        onToggle={() => {
                          if (isCompatible) {
                            onToggleItem(item.id);
                          }
                        }}
                        stopPropagation
                        ariaLabel={lang === 'vi' ? item.name_vi : item.name_en}
                      />
                    </div>
                  </div>

                  <p className="text-xs text-zinc-400 leading-relaxed">
                    {lang === 'vi' ? item.description_vi : item.description_en}
                  </p>
                </div>

                {/* Micro-badge footer */}
                <div className="flex items-center justify-between gap-2 pt-2 border-t border-white/6">
                  {renderMicroBadge(item.safety_level)}
                  <div className="flex items-center gap-1.5 shrink-0">
                    {!isCompatible && (
                      <span className="text-[11px] font-medium text-zinc-500">
                        {lang === 'vi' ? 'Không tương thích' : 'Incompatible'}
                      </span>
                    )}
                    {renderOsBadge(item.os_target)}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
};

import React from 'react';

interface ToggleSwitchProps {
  checked: boolean;
  onToggle: () => void;
  ariaLabel?: string;
  stopPropagation?: boolean;
  disabled?: boolean;
}

export const ToggleSwitch: React.FC<ToggleSwitchProps> = ({
  checked,
  onToggle,
  ariaLabel,
  stopPropagation = false,
  disabled = false,
}) => {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={(e) => {
        if (stopPropagation) {
          e.stopPropagation();
        }
        if (disabled) return;
        onToggle();
      }}
      className={`relative inline-flex h-5 w-9 items-center rounded-full border focus:outline-none toggle-track ${
        disabled
          ? 'cursor-not-allowed opacity-60 bg-white/5 border-white/8'
          : checked
            ? 'cursor-pointer active:scale-96 bg-[#0284C7] border-[#38BDF8]/30 shadow-[inset_0_1px_1px_rgba(255,255,255,0.2)]'
            : 'cursor-pointer active:scale-96 bg-white/8 border-white/10'
      }`}
    >
      <span
        className={`inline-block h-3.5 w-3.5 rounded-full toggle-knob ${
          disabled
            ? 'toggle-knob-off bg-zinc-500'
            : checked
              ? 'toggle-knob-on bg-white shadow-xs'
              : 'toggle-knob-off bg-zinc-400'
        }`}
      />
    </button>
  );
};

import React from 'react';
import { ShieldAlert, ArrowUpRight, ShieldCheck } from 'lucide-react';
import type { Language } from '../../types';

interface AdminModalProps {
  isOpen: boolean;
  onClose: () => void;
  onElevate: () => void;
  lang: Language;
}

export const AdminModal: React.FC<AdminModalProps> = ({
  isOpen,
  onClose,
  onElevate,
  lang,
}) => {
  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/70 backdrop-blur-md animate-fade-in">
      <div className="bg-[#0C1018]/90 backdrop-blur-2xl border border-white/10 rounded-2xl w-full max-w-md p-6 shadow-[inset_0_1px_0_rgba(255,255,255,0.12),0_25px_60px_rgba(0,0,0,0.75)] space-y-5 animate-modal-enter">
        <div className="flex items-start gap-3.5">
          <div className="p-2.5 rounded-xl bg-white/5 border border-white/10 text-sky-400 shrink-0">
            <ShieldAlert className="w-5 h-5" />
          </div>
          <div className="space-y-1">
            <h3 className="text-base font-semibold text-white tracking-tight">
              {lang === 'vi'
                ? 'Yêu cầu quyền Quản trị viên (Administrator)'
                : 'Administrator Privileges Required'}
            </h3>
            <p className="text-xs text-slate-400 leading-relaxed">
              {lang === 'vi'
                ? 'Meya Debloat can thiệp vào các chính sách Group Policy, quản lý dịch vụ hệ thống và gỡ bỏ ứng dụng UWP 2 lớp. Để thực thi thật sự, ứng dụng cần chạy dưới quyền Administrator.'
                : 'Meya Debloat configures Group Policies, manages background services, and removes UWP bloatware. Elevated Administrator privileges are required for live execution.'}
            </p>
          </div>
        </div>

        <div className="bg-white/4 border border-white/8 rounded-xl p-3.5 text-xs text-slate-300 space-y-1.5">
          <div className="flex items-center gap-2 text-sky-400 font-medium">
            <ShieldCheck className="w-4 h-4 shrink-0" />
            <span>
              {lang === 'vi' ? 'Lựa chọn trải nghiệm an toàn:' : 'Safe preview options:'}
            </span>
          </div>
          <p className="text-[11px] text-slate-400 leading-relaxed">
            {lang === 'vi'
              ? 'Bạn vẫn có thể tiếp tục xem trước và chạy thử nghiệm ở chế độ Dry-Run mà không cần quyền Admin.'
              : 'You can still preview and test all features in safe Dry-Run mode without Administrator rights.'}
          </p>
        </div>

        <div className="flex flex-col sm:flex-row items-center gap-2.5 pt-1">
          <button
            type="button"
            onClick={onElevate}
            className="w-full sm:flex-1 inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-xl text-xs font-semibold bg-linear-to-b from-sky-400 to-blue-600 hover:from-sky-300 hover:to-blue-500 text-slate-950 transition-all duration-150 active:scale-98 shadow-[inset_0_1px_0_rgba(255,255,255,0.4),0_6px_20px_rgba(14,165,233,0.28)]"
          >
            <span>
              {lang === 'vi' ? 'Khởi động lại với quyền Admin' : 'Restart as Administrator'}
            </span>
            <ArrowUpRight className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={onClose}
            className="w-full sm:w-auto px-4 py-2.5 rounded-xl text-xs font-medium bg-white/5 hover:bg-white/10 text-slate-300 hover:text-white border border-white/10 transition-all duration-150 active:scale-98"
          >
            {lang === 'vi' ? 'Tiếp tục xem thử' : 'Continue Preview'}
          </button>
        </div>
      </div>
    </div>
  );
};

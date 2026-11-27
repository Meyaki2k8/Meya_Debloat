import React from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ShieldAlert, ArrowUpRight } from 'lucide-react';
import type { Language } from '../../types';

interface AdminModalProps {
  isOpen: boolean;
  onElevate: () => void;
  lang: Language;
}

export const AdminModal: React.FC<AdminModalProps> = ({
  isOpen,
  onElevate,
  lang,
}) => {
  if (!isOpen) return null;

  const handleExit = async () => {
    try {
      await getCurrentWindow().close();
    } catch {
      // Ignore when running outside Tauri webview
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/75 backdrop-blur-md animate-fade-in">
      <div className="bg-[#111216]/95 backdrop-blur-2xl border border-white/10 rounded-2xl w-full max-w-md p-5 sm:p-6 shadow-[inset_0_1px_0_rgba(255,255,255,0.08),0_24px_60px_rgba(0,0,0,0.8)] space-y-4 animate-modal-spring">
        <div className="flex items-start gap-3.5">
          <div className="p-2.5 rounded-xl bg-white/5 border border-white/8 text-zinc-300 shrink-0">
            <ShieldAlert className="w-5 h-5" />
          </div>
          <div className="space-y-1.5">
            <h3 className="text-base font-semibold text-white tracking-tight">
              {lang === 'vi'
                ? 'Yêu cầu quyền Quản trị viên (Administrator)'
                : 'Administrator Privileges Required'}
            </h3>
            <p className="text-xs text-zinc-400 leading-relaxed">
              {lang === 'vi'
                ? 'Meya Debloat cần quyền Administrator để áp dụng chính sách hệ thống, tối ưu dịch vụ và gỡ bỏ các ứng dụng cài sẵn'
                : 'Meya Debloat requires Administrator privileges to apply system policies, manage services, and remove pre-installed apps'}
            </p>
          </div>
        </div>

        <div className="flex flex-col sm:flex-row items-center gap-2.5">
          <button
            type="button"
            onClick={onElevate}
            className="w-full sm:flex-1 whitespace-nowrap inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-xl text-xs font-semibold bg-linear-to-b from-[#38BDF8] to-[#0284C7] hover:from-[#52C7FA] hover:to-[#0393DC] text-zinc-950 cursor-pointer motion-interactive active:scale-98 shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_2px_10px_rgba(2,132,199,0.22)]"
          >
            <span>
              {lang === 'vi' ? 'Khởi động lại với quyền Admin' : 'Restart as Administrator'}
            </span>
            <ArrowUpRight className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={handleExit}
            className="w-full sm:w-auto whitespace-nowrap px-4 py-2.5 rounded-xl text-xs font-medium bg-white/5 hover:bg-white/9 text-zinc-300 hover:text-white border border-white/10 hover:border-white/16 cursor-pointer motion-interactive active:scale-98"
          >
            {lang === 'vi' ? 'Thoát' : 'Exit'}
          </button>
        </div>
      </div>
    </div>
  );
};

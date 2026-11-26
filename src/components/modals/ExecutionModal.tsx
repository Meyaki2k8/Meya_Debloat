import React from 'react';
import { CheckCircle2, ShieldCheck, AlertCircle, Loader2, Info } from 'lucide-react';
import type { ProgressUpdate, ExecutionResult, Language } from '../../types';

interface ExecutionModalProps {
  isOpen: boolean;
  onClose: () => void;
  progress: ProgressUpdate | null;
  result: ExecutionResult | null;
  dryRun: boolean;
  lang: Language;
}

export const ExecutionModal: React.FC<ExecutionModalProps> = ({
  isOpen,
  onClose,
  progress,
  result,
  dryRun,
  lang,
}) => {
  if (!isOpen) return null;

  const isCompleted = result !== null || progress?.is_completed;
  const currentPercentage = progress?.percentage ?? (result ? 100 : 0);

  const getStepText = () => {
    if (result) {
      return lang === 'vi' ? result.message_vi : result.message_en;
    }
    if (progress) {
      return lang === 'vi' ? progress.step_name_vi : progress.step_name_en;
    }
    return lang === 'vi' ? 'Đang chuẩn bị môi trường...' : 'Preparing environment...';
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/80 backdrop-blur-md animate-fade-in">
      <div className="bg-[#0F141F]/95 backdrop-blur-xl border border-white/[0.08] rounded-2xl w-full max-w-lg p-6 sm:p-8 shadow-2xl relative overflow-hidden">
        <div className="relative z-10 flex flex-col items-center text-center space-y-5">
          {/* Icon state */}
          <div className="w-14 h-14 rounded-2xl bg-[#121723] border border-white/[0.08] flex items-center justify-center shadow-inner">
            {isCompleted ? (
              <CheckCircle2 className="w-7 h-7 text-emerald-400" />
            ) : progress?.error ? (
              <AlertCircle className="w-7 h-7 text-rose-400" />
            ) : (
              <Loader2 className="w-7 h-7 text-sky-400 animate-spin" />
            )}
          </div>

          {/* Title & Mode */}
          <div>
            <h3 className="text-lg font-bold text-white tracking-tight">
              {isCompleted
                ? lang === 'vi'
                  ? 'Quá trình hoàn tất'
                  : 'Process Completed'
                : lang === 'vi'
                  ? 'Đang tiến hành tối ưu hóa'
                  : 'Optimization in Progress'}
            </h3>
            {dryRun && (
              <div className="mt-2 inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-full bg-emerald-500/10 text-emerald-400 text-xs border border-emerald-500/20 font-medium">
                <ShieldCheck className="w-3.5 h-3.5" />
                <span>
                  {lang === 'vi'
                    ? 'Chế độ mô phỏng an toàn (Dry-Run)'
                    : 'Safe Simulation (Dry-Run)'}
                </span>
              </div>
            )}
          </div>

          {/* Smooth Progress Bar */}
          <div className="w-full space-y-2">
            <div className="flex justify-between text-xs font-semibold">
              <span className="text-slate-400">
                {lang === 'vi' ? 'Tiến độ' : 'Progress'}
              </span>
              <span className="text-sky-300 font-mono">{currentPercentage}%</span>
            </div>
            <div className="w-full h-2 bg-[#121723] rounded-full overflow-hidden p-0.5 border border-white/[0.06]">
              <div
                className="h-full bg-linear-to-r from-sky-400 to-cyan-400 rounded-full transition-all duration-300 ease-out shadow-sm shadow-sky-500/30"
                style={{ width: `${currentPercentage}%` }}
              />
            </div>
          </div>

          {/* Current Status Message */}
          <p className="text-sm text-slate-300 min-h-[3rem] flex items-center justify-center px-4 leading-relaxed">
            {getStepText()}
          </p>

          {/* Windows Restore Point vs Local Backup status banner */}
          {result && !result.dry_run && (
            <div className="w-full text-left p-3.5 rounded-xl bg-[#121723] border border-white/[0.06] text-xs space-y-1.5">
              {result.restore_point_created ? (
                <div className="flex items-center gap-2 text-emerald-400 font-medium">
                  <CheckCircle2 className="w-4 h-4 shrink-0" />
                  <span>
                    {lang === 'vi'
                      ? 'Điểm khôi phục Windows (Restore Point) đã được tạo thành công.'
                      : 'Windows System Restore Point was successfully created.'}
                  </span>
                </div>
              ) : (
                <div className="flex items-center gap-2 text-amber-300 font-medium">
                  <Info className="w-4 h-4 shrink-0" />
                  <span>
                    {lang === 'vi'
                      ? 'Đã lưu bản sao lưu JSON cục bộ (Điểm khôi phục Windows bỏ qua do môi trường hoặc chính sách 24h).'
                      : 'Local JSON snapshot saved (Windows restore point skipped due to environment or 24h limit).'}
                  </span>
                </div>
              )}
              {result.backup_file_created && (
                <p className="text-[11px] text-slate-400 font-mono truncate">
                  {lang === 'vi' ? 'File sao lưu: ' : 'Backup file: '}
                  {result.backup_file_created}
                </p>
              )}
            </div>
          )}

          {/* Action Button */}
          {isCompleted && (
            <button
              onClick={onClose}
              className="w-full py-2.5 px-4 rounded-xl text-sm font-semibold bg-linear-to-r from-cyan-500 to-blue-600 hover:from-cyan-400 hover:to-blue-500 text-white shadow-lg shadow-cyan-500/20 transition-all duration-150 active:scale-[0.99]"
            >
              {lang === 'vi' ? 'Đóng lại' : 'Close'}
            </button>
          )}
        </div>
      </div>
    </div>
  );
};

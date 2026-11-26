import React, { useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  RotateCcw,
  FileText,
  ShieldCheck,
  ShieldAlert,
  Clock,
  CheckCircle2,
  FolderArchive,
  Loader2,
  Wrench,
  RefreshCw,
  ShoppingBag,
  Cpu,
} from 'lucide-react';
import type { BackupData, Language } from '../types';

interface SettingsViewProps {
  dryRun: boolean;
  onToggleDryRun: (enabled: boolean) => void;
  onRollback: (backupId?: string) => Promise<void>;
  onExportDiagnostics: () => void;
  backups: BackupData[];
  lang: Language;
  rollbackStatus: string | null;
  diagnosticPath: string | null;
  isAdmin: boolean;
}

export const SettingsView: React.FC<SettingsViewProps> = ({
  dryRun,
  onToggleDryRun,
  onRollback,
  onExportDiagnostics,
  backups,
  lang,
  rollbackStatus,
  diagnosticPath,
  isAdmin,
}) => {
  const [selectedBackupId, setSelectedBackupId] = useState<string>('');
  const [isRollingBack, setIsRollingBack] = useState(false);
  const [quickFixLoading, setQuickFixLoading] = useState<string | null>(null);
  const [quickFixStatus, setQuickFixStatus] = useState<string | null>(null);

  const handleRollbackClick = async () => {
    setIsRollingBack(true);
    try {
      await onRollback(selectedBackupId || undefined);
    } finally {
      setIsRollingBack(false);
    }
  };

  const handleRunQuickFix = async (fixId: string) => {
    setQuickFixLoading(fixId);
    setQuickFixStatus(null);
    try {
      const msg = await invoke<string>('run_quick_fix_command', {
        fixId,
        dryRun,
      });
      setQuickFixStatus(msg);
    } catch (err: unknown) {
      const errorMsg = err instanceof Error ? err.message : String(err);
      setQuickFixStatus(
        lang === 'vi' ? `Lỗi: ${errorMsg}` : `Error: ${errorMsg}`
      );
    } finally {
      setQuickFixLoading(null);
    }
  };

  return (
    <div className="animate-tab-enter space-y-6 max-w-5xl mx-auto py-2">
      {/* Title */}
      <div>
        <h2 className="text-xl font-bold text-white">
          {lang === 'vi' ? 'Cài đặt & Khôi phục hệ thống' : 'Settings & System Recovery'}
        </h2>
        <p className="text-xs text-zinc-400 mt-1 max-w-2xl">
          {lang === 'vi'
            ? 'Quản lý các bản sao lưu an toàn, sửa nhanh các vấn đề giao diện phổ biến và tùy chỉnh chế độ thực thi.'
            : 'Manage safe recovery snapshots, run quick remedies for UI glitches, and configure execution modes.'}
        </p>
      </div>

      {/* Sửa lỗi nhanh an toàn (Quick Fixes) */}
      <div className="bg-[#0E121B] border border-white/[0.06] rounded-2xl p-5 space-y-4 shadow-sm">
        <div className="flex items-center gap-2.5">
          <div className="w-8 h-8 rounded-lg bg-sky-500/10 border border-sky-500/20 flex items-center justify-center shrink-0">
            <Wrench className="w-4 h-4 text-sky-400" />
          </div>
          <div>
            <h3 className="text-sm font-semibold text-white">
              {lang === 'vi' ? 'Sửa lỗi nhanh an toàn' : 'Safe Quick Fixes'}
            </h3>
            <p className="text-xs text-slate-400 mt-0.5">
              {lang === 'vi'
                ? 'Khắc phục nhanh các sự cố thanh tác vụ, làm mới kho ứng dụng hoặc đặt lại dịch vụ nền.'
                : 'Quick remedies for common taskbar glitches, store cache reload, or background service reset.'}
            </p>
          </div>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-3 gap-3.5">
          {/* Fix 1: Restart Explorer */}
          <div className="p-4 rounded-xl bg-[#121723] hover:bg-[#161D2C] border border-white/[0.06] shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)] transition-all flex flex-col justify-between gap-3.5">
            <div className="space-y-1.5">
              <div className="flex items-center gap-2 text-white font-medium text-xs">
                <RefreshCw className="w-4 h-4 text-sky-400" />
                <span>{lang === 'vi' ? 'Khởi động lại Explorer' : 'Restart Explorer'}</span>
              </div>
              <p className="text-[12px] text-slate-400 leading-relaxed">
                {lang === 'vi'
                  ? 'Khắc phục lỗi thanh Taskbar, Start Menu hoặc icon chưa cập nhật sau khi dọn dẹp.'
                  : 'Reloads Taskbar, Start Menu, or desktop icons after system debloat.'}
              </p>
            </div>
            <div className="flex justify-end">
              <button
                onClick={() => handleRunQuickFix('restart_explorer')}
                disabled={quickFixLoading !== null}
                className="px-3.5 py-1.5 rounded-lg text-xs font-semibold bg-white/[0.06] hover:bg-white/[0.10] text-slate-200 hover:text-white border border-white/[0.08] transition-all duration-150 active:scale-[0.985] disabled:opacity-50"
              >
                {quickFixLoading === 'restart_explorer' ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin mx-auto text-sky-400" />
                ) : (
                  <span>{lang === 'vi' ? 'Chạy ngay' : 'Execute'}</span>
                )}
              </button>
            </div>
          </div>

          {/* Fix 2: Reset Store Cache */}
          <div className="p-4 rounded-xl bg-[#121723] hover:bg-[#161D2C] border border-white/[0.06] shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)] transition-all flex flex-col justify-between gap-3.5">
            <div className="space-y-1.5">
              <div className="flex items-center gap-2 text-white font-medium text-xs">
                <ShoppingBag className="w-4 h-4 text-sky-400" />
                <span>{lang === 'vi' ? 'Làm mới cache Store' : 'Reset Store Cache'}</span>
              </div>
              <p className="text-[12px] text-slate-400 leading-relaxed">
                {lang === 'vi'
                  ? 'Dọn dẹp bộ nhớ đệm tải của Microsoft Store nếu gặp lỗi không tải được ứng dụng.'
                  : 'Clears Store download cache if Microsoft Store has download or launch issues.'}
              </p>
            </div>
            <div className="flex justify-end">
              <button
                onClick={() => handleRunQuickFix('reset_store')}
                disabled={quickFixLoading !== null}
                className="px-3.5 py-1.5 rounded-lg text-xs font-semibold bg-white/[0.06] hover:bg-white/[0.10] text-slate-200 hover:text-white border border-white/[0.08] transition-all duration-150 active:scale-[0.985] disabled:opacity-50"
              >
                {quickFixLoading === 'reset_store' ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin mx-auto text-sky-400" />
                ) : (
                  <span>{lang === 'vi' ? 'Làm mới' : 'Reset'}</span>
                )}
              </button>
            </div>
          </div>

          {/* Fix 3: Restore Windows AI Service */}
          <div className="p-4 rounded-xl bg-[#121723] hover:bg-[#161D2C] border border-white/[0.06] shadow-[inset_0_1px_0_0_rgba(255,255,255,0.06)] transition-all flex flex-col justify-between gap-3.5">
            <div className="space-y-1.5">
              <div className="flex items-center gap-2 text-white font-medium text-xs">
                <Cpu className="w-4 h-4 text-sky-400" />
                <span>{lang === 'vi' ? 'Dịch vụ nền Windows AI' : 'Windows AI Services'}</span>
              </div>
              <p className="text-[12px] text-slate-400 leading-relaxed">
                {lang === 'vi'
                  ? 'Khôi phục mặc định dịch vụ nền Windows AI để các tính năng hệ thống phụ thuộc hoạt động bình thường.'
                  : 'Resets Windows AI background services to Manual mode for dependent features.'}
              </p>
            </div>
            <div className="flex justify-end">
              <button
                onClick={() => handleRunQuickFix('restore_ai_service')}
                disabled={quickFixLoading !== null}
                className="px-3.5 py-1.5 rounded-lg text-xs font-semibold bg-white/[0.06] hover:bg-white/[0.10] text-slate-200 hover:text-white border border-white/[0.08] transition-all duration-150 active:scale-[0.985] disabled:opacity-50"
              >
                {quickFixLoading === 'restore_ai_service' ? (
                  <Loader2 className="w-3.5 h-3.5 animate-spin mx-auto text-sky-400" />
                ) : (
                  <span>{lang === 'vi' ? 'Khôi phục' : 'Restore'}</span>
                )}
              </button>
            </div>
          </div>
        </div>

        {quickFixStatus && (
          <div className="p-3 rounded-xl bg-sky-950/30 border border-sky-500/30 text-xs text-sky-300 flex items-center gap-2">
            <CheckCircle2 className="w-4 h-4 text-sky-400 shrink-0" />
            <span>{quickFixStatus}</span>
          </div>
        )}
      </div>

      {/* One-Click Rollback & Diagnostics Buttons */}
      <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
        {/* Rollback Card */}
        <div className="bg-[#0E121B] border border-white/[0.06] rounded-2xl p-5 flex flex-col justify-between gap-4 shadow-sm">
          <div className="space-y-1.5">
            <div className="flex items-center gap-2.5">
              <div className="w-8 h-8 rounded-lg bg-sky-500/10 border border-sky-500/20 flex items-center justify-center shrink-0">
                <RotateCcw className="w-4 h-4 text-sky-400" />
              </div>
              <h3 className="text-sm font-semibold text-white">
                {lang === 'vi' ? 'Hoàn tác 1 chạm (Rollback)' : 'One-Click Rollback'}
              </h3>
            </div>
            <p className="text-xs text-slate-400 leading-relaxed">
              {lang === 'vi'
                ? 'Khôi phục toàn bộ các giá trị Registry và trạng thái Dịch vụ về đúng mốc trước khi dọn dẹp từ bản sao lưu JSON.'
                : 'Restores all modified Registry keys and Service states from the selected backup file.'}
            </p>
          </div>

          <div className="space-y-3">
            {backups.length > 0 && (
              <div>
                <label className="text-[11px] font-medium text-slate-400 mb-1 block">
                  {lang === 'vi' ? 'Chọn bản sao lưu muốn khôi phục:' : 'Select backup to restore:'}
                </label>
                <select
                  value={selectedBackupId}
                  onChange={(e) => setSelectedBackupId(e.target.value)}
                  className="w-full text-xs bg-black/40 border border-white/[0.08] rounded-lg p-2 text-slate-200 focus:outline-none focus:border-sky-500/50"
                >
                  <option value="">
                    {lang === 'vi'
                      ? `-- Bản sao lưu mới nhất (${backups[0].timestamp}) --`
                      : `-- Latest Backup (${backups[0].timestamp}) --`}
                  </option>
                  {backups.map((b) => (
                    <option key={b.backup_id} value={b.backup_id}>
                      {b.timestamp} ({b.registry_entries.length} reg, {b.service_entries.length} svc)
                      {b.dry_run ? (lang === 'vi' ? ' [Thử nghiệm]' : ' [Dry-Run]') : ''}
                    </option>
                  ))}
                </select>
              </div>
            )}

            <div className="flex justify-end">
              <button
                onClick={handleRollbackClick}
                disabled={isRollingBack || backups.length === 0}
                className="w-full sm:w-auto inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-xl text-xs font-semibold bg-white/[0.06] hover:bg-white/[0.10] disabled:opacity-50 text-white border border-white/[0.08] transition-all duration-150 active:scale-[0.985]"
              >
                {isRollingBack ? (
                  <>
                    <Loader2 className="w-4 h-4 animate-spin text-sky-400" />
                    <span>{lang === 'vi' ? 'Đang hoàn tác...' : 'Rolling back...'}</span>
                  </>
                ) : (
                  <>
                    <RotateCcw className="w-4 h-4 text-sky-400" />
                    <span>
                      {backups.length === 0
                        ? lang === 'vi'
                          ? 'Chưa có bản sao lưu'
                          : 'No backups available'
                        : lang === 'vi'
                          ? 'Hoàn tác bản sao lưu đã chọn'
                          : 'Rollback Selected Backup'}
                    </span>
                  </>
                )}
              </button>
            </div>
          </div>
        </div>

        {/* Diagnostics Card */}
        <div className="bg-[#0E121B] border border-white/[0.06] rounded-2xl p-5 flex flex-col justify-between gap-4 shadow-sm">
          <div className="space-y-1.5">
            <div className="flex items-center gap-2.5">
              <div className="w-8 h-8 rounded-lg bg-sky-500/10 border border-sky-500/20 flex items-center justify-center shrink-0">
                <FileText className="w-4 h-4 text-sky-400" />
              </div>
              <h3 className="text-sm font-semibold text-white">
                {lang === 'vi' ? 'Xuất báo cáo chẩn đoán' : 'Export Diagnostics'}
              </h3>
            </div>
            <p className="text-xs text-slate-400 leading-relaxed">
              {lang === 'vi'
                ? 'Tổng hợp thông tin phần cứng, phiên bản Windows, trạng thái dịch vụ và nhật ký thực thi vào file văn bản để tra cứu.'
                : 'Generates a detailed summary of hardware specs, Windows build, service statuses, and logs into a text report.'}
            </p>
          </div>

          <div className="flex justify-end">
            <button
              onClick={onExportDiagnostics}
              className="w-full sm:w-auto inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-xl text-xs font-semibold bg-white/[0.06] hover:bg-white/[0.10] text-white border border-white/[0.08] transition-all duration-150 active:scale-[0.985]"
            >
              <FileText className="w-4 h-4 text-sky-400" />
              <span>{lang === 'vi' ? 'Xuất file chẩn đoán' : 'Export Report'}</span>
            </button>
          </div>
        </div>
      </div>

      {/* Thông báo kết quả Rollback hoặc Diagnostics */}
      {rollbackStatus && (
        <div className="p-3.5 rounded-xl bg-sky-950/30 border border-sky-500/30 text-xs text-sky-200 flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4 text-sky-400 shrink-0" />
          <span>{rollbackStatus}</span>
        </div>
      )}

      {diagnosticPath && (
        <div className="p-3.5 rounded-xl bg-sky-950/30 border border-sky-500/30 text-xs text-sky-200 flex items-center gap-2">
          <CheckCircle2 className="w-4 h-4 text-sky-400 shrink-0" />
          <span className="truncate">
            {lang === 'vi' ? 'Đã xuất file thành công tại: ' : 'Report exported to: '}
            <strong className="text-white font-mono">{diagnosticPath}</strong>
          </span>
        </div>
      )}

      {/* Safety & Execution Mode Card (Dry-Run): Đặt tinh gọn ở phần dưới để không lấn át khu vực sao lưu */}
      <div className="bg-[#0E121B] border border-white/[0.06] rounded-2xl p-4.5 space-y-3 shadow-sm">
        <div className="flex items-center justify-between gap-4">
          <div className="flex items-center gap-3">
            <div className="w-7 h-7 rounded-lg bg-sky-500/10 border border-sky-500/20 flex items-center justify-center shrink-0">
              <ShieldCheck className="w-4 h-4 text-sky-400" />
            </div>
            <div>
              <h4 className="text-xs font-semibold text-slate-200">
                {lang === 'vi'
                  ? 'Chế độ thử nghiệm an toàn (Dry-Run)'
                  : 'Safe Simulation Mode (Dry-Run)'}
              </h4>
              <p className="text-[11px] text-slate-400 mt-0.5 max-w-xl">
                {lang === 'vi'
                  ? 'Tính toán toàn bộ tác vụ và ghi nhật ký giả lập nhưng KHÔNG ghi đè bất kỳ dữ liệu nào trên Windows thật.'
                  : 'Simulates all optimization routines without altering your actual Windows system.'}
              </p>
            </div>
          </div>

          <button
            type="button"
            role="switch"
            aria-checked={dryRun}
            onClick={() => onToggleDryRun(!dryRun)}
            className={`relative inline-flex h-5 w-9 items-center rounded-full transition-colors duration-200 focus:outline-none shrink-0 ${
              dryRun ? 'bg-[#0284C7]' : 'bg-[#1D2433] border border-white/[0.08]'
            }`}
          >
            <span
              className={`inline-block h-3.5 w-3.5 transform rounded-full transition-transform duration-200 ${
                dryRun ? 'translate-x-4.5 bg-[#F8FAFC] shadow-xs' : 'translate-x-0.5 bg-[#7B869C]'
              }`}
            />
          </button>
        </div>

        {!isAdmin && !dryRun && (
          <div className="p-3 rounded-xl bg-amber-950/30 border border-amber-500/30 text-amber-300 text-xs flex items-center gap-2">
            <ShieldAlert className="w-4 h-4 shrink-0" />
            <span>
              {lang === 'vi'
                ? 'Lưu ý: Bạn đang tắt Dry-Run nhưng chưa cấp quyền Quản trị (Admin). Vui lòng khởi động lại app dưới quyền Admin để thực thi thật thành công.'
                : 'Notice: Dry-Run is off but app is not running as Administrator. Please relaunch as Admin for real changes to take effect.'}
            </span>
          </div>
        )}
      </div>

      {/* Snapshot History Table */}
      {backups.length > 0 && (
        <div className="bg-[#0E121B] border border-white/[0.06] rounded-2xl p-5 space-y-3 shadow-sm">
          <div className="flex items-center gap-2 text-white font-semibold text-xs">
            <FolderArchive className="w-4 h-4 text-sky-400" />
            <span>{lang === 'vi' ? 'Lịch sử bản sao lưu hệ thống' : 'System Backup History'}</span>
          </div>

          <div className="space-y-2">
            {backups.map((b) => (
              <div
                key={b.backup_id}
                className="p-3 rounded-xl bg-[#121723] border border-white/[0.06] flex items-center justify-between text-xs"
              >
                <div className="flex items-center gap-2">
                  <Clock className="w-3.5 h-3.5 text-slate-500" />
                  <span className="font-mono text-slate-300">{b.timestamp}</span>
                  {b.dry_run && (
                    <span className="text-[10px] px-1.5 py-0.5 rounded bg-sky-500/10 text-sky-300 border border-sky-500/20">
                      {lang === 'vi' ? 'Thử nghiệm' : 'Dry-Run'}
                    </span>
                  )}
                </div>
                <div className="text-slate-400 text-[11px] font-mono">
                  {b.registry_entries.length} reg • {b.service_entries.length} svc
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};

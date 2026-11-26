import React, { useState, useEffect, useCallback } from 'react';
import { invoke } from '@tauri-apps/api/core';
import {
  ShieldCheck,
  ShieldAlert,
  Wrench,
  History,
  Plus,
  ExternalLink,
  RefreshCw,
  ShoppingBag,
  FolderOpen,
  CheckCircle2,
  AlertCircle,
  Loader2,
  Clock,
  HardDrive,
  Cpu,
  FileWarning,
  Lock,
} from 'lucide-react';
import type {
  RestorePointStatus,
  FixRestoreResult,
  RestorePointEntry,
  Language,
} from '../types';

interface RestoreViewProps {
  dryRun: boolean;
  lang: Language;
  isAdmin: boolean;
  onOpenAdminModal: () => void;
}

export const RestoreView: React.FC<RestoreViewProps> = ({
  dryRun,
  lang,
  isAdmin,
  onOpenAdminModal,
}) => {
  const [status, setStatus] = useState<RestorePointStatus | null>(null);
  const [restorePoints, setRestorePoints] = useState<RestorePointEntry[]>([]);
  const [isLoadingStatus, setIsLoadingStatus] = useState(false);
  const [isFixing, setIsFixing] = useState(false);
  const [fixFeedback, setFixFeedback] = useState<{
    ok: boolean;
    message: string;
  } | null>(null);

  const [descriptionInput, setDescriptionInput] = useState('');
  const [isCreating, setIsCreating] = useState(false);
  const [createFeedback, setCreateFeedback] = useState<{
    ok: boolean;
    message: string;
  } | null>(null);

  const [quickFixLoading, setQuickFixLoading] = useState<string | null>(null);
  const [quickFixMessage, setQuickFixMessage] = useState<string | null>(null);

  const loadRestoreData = useCallback(async () => {
    setIsLoadingStatus(true);
    try {
      const [st, points] = await Promise.all([
        invoke<RestorePointStatus>('check_restore_point_status'),
        invoke<RestorePointEntry[]>('list_restore_points'),
      ]);
      setStatus(st);
      setRestorePoints(points);
    } catch (err) {
      console.warn('RestoreView IPC fallback (browser preview):', err);
      setStatus({
        rstrui_exists: true,
        policy_blocked: false,
        policy_disable_sr: false,
        policy_disable_config: false,
        vss_start_type: 3,
        vss_disabled: false,
        swprv_start_type: 3,
        swprv_disabled: false,
        system_protection_enabled: true,
        is_healthy: true,
        summary_vi:
          'Windows System Restore đang hoạt động bình thường và sẵn sàng bảo vệ ổ đĩa C:.',
        summary_en:
          'Windows System Restore is healthy and actively protecting drive C:.',
      });
      setRestorePoints([
        {
          sequence_number: 12,
          description: 'Meya Debloat Pre-Optimization',
          creation_time: '2026-11-26 14:20:00',
          restore_point_type: 'Thay đổi cấu hình',
        },
      ]);
    } finally {
      setIsLoadingStatus(false);
    }
  }, []);

  useEffect(() => {
    queueMicrotask(() => {
      loadRestoreData();
    });
  }, [loadRestoreData]);

  const handleFixIssues = async () => {
    if (!isAdmin) {
      onOpenAdminModal();
      return;
    }

    setIsFixing(true);
    setFixFeedback(null);
    try {
      const res = await invoke<FixRestoreResult>('fix_restore_point_issues');
      setStatus(res.status);
      setFixFeedback({
        ok: res.success,
        message: lang === 'vi' ? res.message_vi : res.message_en,
      });
      if (res.success) {
        const points = await invoke<RestorePointEntry[]>('list_restore_points');
        setRestorePoints(points);
      }
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      setFixFeedback({ ok: false, message: msg });
    } finally {
      setIsFixing(false);
    }
  };

  const handleCreateRestorePoint = async () => {
    if (!isAdmin) {
      onOpenAdminModal();
      return;
    }

    setIsCreating(true);
    setCreateFeedback(null);
    try {
      const msg = await invoke<string>('create_restore_point_manual', {
        description: descriptionInput,
      });
      setCreateFeedback({ ok: true, message: msg });
      setDescriptionInput('');
      await loadRestoreData();
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      setCreateFeedback({ ok: false, message: msg });
    } finally {
      setIsCreating(false);
    }
  };

  const handleOpenSystemRestoreUI = async () => {
    setCreateFeedback(null);
    try {
      await invoke('open_system_restore_ui');
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      setCreateFeedback({ ok: false, message: msg });
    }
  };

  const handleRunQuickFix = async (fixId: string) => {
    setQuickFixLoading(fixId);
    setQuickFixMessage(null);
    try {
      const msg = await invoke<string>('run_quick_fix_command', {
        fixId,
        dryRun,
      });
      setQuickFixMessage(msg);
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      setQuickFixMessage(lang === 'vi' ? `Lỗi: ${msg}` : `Error: ${msg}`);
    } finally {
      setQuickFixLoading(null);
    }
  };

  const handleOpenLogsFolder = async () => {
    try {
      await invoke('open_logs_folder');
    } catch (err) {
      console.warn('Open logs folder error:', err);
    }
  };

  return (
    <div className="w-full px-5 lg:px-7 space-y-6">
      {/* Minimalist Hero Header */}
      <div className="flex flex-col sm:flex-row sm:items-end justify-between gap-4">
        <div className="space-y-1">
          <h1 className="text-2xl font-semibold tracking-tight text-white">
            {lang === 'vi' ? 'Khôi phục & Bảo vệ hệ thống' : 'System Restore & Protection'}
          </h1>
          <p className="text-sm text-slate-400 max-w-2xl">
            {lang === 'vi'
              ? 'Quản lý Điểm khôi phục Windows, tự động khắc phục lỗi bị tắt trên Windows Custom và sửa nhanh giao diện.'
              : 'Manage Windows Restore Points, auto-repair stripped Custom Windows policies, and run quick repairs.'}
          </p>
        </div>

        <button
          type="button"
          onClick={loadRestoreData}
          disabled={isLoadingStatus || isFixing || isCreating}
          className="inline-flex items-center justify-center gap-2 px-3.5 py-2 rounded-xl text-xs font-semibold bg-white/8 hover:bg-white/14 text-white border border-white/14 transition-all duration-150 active:scale-98 shrink-0 disabled:opacity-50"
        >
          <RefreshCw
            className={`w-3.5 h-3.5 ${isLoadingStatus ? 'animate-spin text-sky-400' : ''}`}
          />
          <span>{lang === 'vi' ? 'Kiểm tra lại' : 'Recheck'}</span>
        </button>
      </div>

      {/* Block A: Windows Restore Point Status & Auto-Fix Custom Windows */}
      <section className="bg-white/4 backdrop-blur-xl border border-white/8 rounded-2xl p-5 space-y-4 shadow-[inset_0_1px_0_rgba(255,255,255,0.08)]">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
          <div className="flex items-start gap-3">
            <div
              className={`w-9 h-9 rounded-xl border flex items-center justify-center shrink-0 ${
                status?.is_healthy
                  ? 'bg-emerald-500/10 border-emerald-500/25 text-emerald-400'
                  : 'bg-amber-500/10 border-amber-500/25 text-amber-400'
              }`}
            >
              {status?.is_healthy ? (
                <ShieldCheck className="w-5 h-5" />
              ) : (
                <ShieldAlert className="w-5 h-5" />
              )}
            </div>
            <div className="space-y-0.5">
              <h2 className="text-sm font-semibold text-white">
                {lang === 'vi'
                  ? 'Trạng thái Windows Restore Point & Tương thích Windows Custom'
                  : 'Windows Restore Point Status & Custom OS Repair'}
              </h2>
              <p className="text-xs text-slate-400">
                {status
                  ? lang === 'vi'
                    ? status.summary_vi
                    : status.summary_en
                  : lang === 'vi'
                    ? 'Đang kiểm tra dịch vụ và chính sách hệ thống...'
                    : 'Checking system services and policies...'}
              </p>
            </div>
          </div>

          {status && !status.is_healthy && (
            <button
              type="button"
              onClick={handleFixIssues}
              disabled={isFixing}
              className="inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-4 py-2 rounded-xl text-xs font-semibold bg-linear-to-b from-amber-300 to-amber-500 hover:from-amber-200 hover:to-amber-400 text-slate-950 shadow-[inset_0_1px_0_rgba(255,255,255,0.45),0_6px_18px_rgba(245,158,11,0.25)] transition-all duration-150 active:scale-98 disabled:opacity-60"
            >
              {isFixing ? (
                <>
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  <span>{lang === 'vi' ? 'Đang sửa lỗi...' : 'Repairing...'}</span>
                </>
              ) : (
                <>
                  <Wrench className="w-3.5 h-3.5" />
                  <span>
                    {lang === 'vi' ? 'Sửa lỗi & Bật Khôi phục' : 'Fix & Enable Restore'}
                  </span>
                </>
              )}
            </button>
          )}
        </div>

        {/* 4 Status Indicators */}
        {status && (
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
            {/* 1. rstrui.exe */}
            <div className="p-3.5 rounded-xl bg-white/3 border border-white/6 flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 min-w-0">
                <FileWarning
                  className={`w-4 h-4 shrink-0 ${
                    status.rstrui_exists ? 'text-emerald-400' : 'text-rose-400'
                  }`}
                />
                <div className="min-w-0">
                  <div className="text-xs font-medium text-slate-200 truncate">
                    {lang === 'vi' ? 'Tệp hệ thống (rstrui)' : 'System File (rstrui)'}
                  </div>
                  <div className="text-[11px] text-slate-400">
                    {status.rstrui_exists
                      ? lang === 'vi'
                        ? 'Sẵn sàng'
                        : 'Present'
                      : lang === 'vi'
                        ? 'Bị cắt bỏ'
                        : 'Missing'}
                  </div>
                </div>
              </div>
              <span
                className={`w-2 h-2 rounded-full shrink-0 ${
                  status.rstrui_exists ? 'bg-emerald-400' : 'bg-rose-400'
                }`}
              />
            </div>

            {/* 2. Group Policy */}
            <div className="p-3.5 rounded-xl bg-white/3 border border-white/6 flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 min-w-0">
                <Lock
                  className={`w-4 h-4 shrink-0 ${
                    !status.policy_blocked ? 'text-emerald-400' : 'text-amber-400'
                  }`}
                />
                <div className="min-w-0">
                  <div className="text-xs font-medium text-slate-200 truncate">
                    {lang === 'vi' ? 'Chính sách hệ thống' : 'System Policies'}
                  </div>
                  <div className="text-[11px] text-slate-400">
                    {!status.policy_blocked
                      ? lang === 'vi'
                        ? 'Không chặn'
                        : 'Unlocked'
                      : lang === 'vi'
                        ? 'Đang bị khóa'
                        : 'Blocked'}
                  </div>
                </div>
              </div>
              <span
                className={`w-2 h-2 rounded-full shrink-0 ${
                  !status.policy_blocked ? 'bg-emerald-400' : 'bg-amber-400'
                }`}
              />
            </div>

            {/* 3. VSS & swprv services */}
            <div className="p-3.5 rounded-xl bg-white/3 border border-white/6 flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 min-w-0">
                <Cpu
                  className={`w-4 h-4 shrink-0 ${
                    !status.vss_disabled && !status.swprv_disabled
                      ? 'text-emerald-400'
                      : 'text-amber-400'
                  }`}
                />
                <div className="min-w-0">
                  <div className="text-xs font-medium text-slate-200 truncate">
                    {lang === 'vi' ? 'Dịch vụ VSS & swprv' : 'VSS & swprv Services'}
                  </div>
                  <div className="text-[11px] text-slate-400">
                    {!status.vss_disabled && !status.swprv_disabled
                      ? lang === 'vi'
                        ? 'Hoạt động tốt'
                        : 'Ready'
                      : lang === 'vi'
                        ? 'Đang bị vô hiệu hóa'
                        : 'Disabled'}
                  </div>
                </div>
              </div>
              <span
                className={`w-2 h-2 rounded-full shrink-0 ${
                  !status.vss_disabled && !status.swprv_disabled
                    ? 'bg-emerald-400'
                    : 'bg-amber-400'
                }`}
              />
            </div>

            {/* 4. System Protection C: */}
            <div className="p-3.5 rounded-xl bg-white/3 border border-white/6 flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 min-w-0">
                <HardDrive
                  className={`w-4 h-4 shrink-0 ${
                    status.system_protection_enabled ? 'text-emerald-400' : 'text-amber-400'
                  }`}
                />
                <div className="min-w-0">
                  <div className="text-xs font-medium text-slate-200 truncate">
                    {lang === 'vi' ? 'Bảo vệ hệ thống (Ổ C:)' : 'System Protection (C:)'}
                  </div>
                  <div className="text-[11px] text-slate-400">
                    {status.system_protection_enabled
                      ? lang === 'vi'
                        ? 'Đang bật'
                        : 'Enabled'
                      : lang === 'vi'
                        ? 'Đang tắt'
                        : 'Disabled'}
                  </div>
                </div>
              </div>
              <span
                className={`w-2 h-2 rounded-full shrink-0 ${
                  status.system_protection_enabled ? 'bg-emerald-400' : 'bg-amber-400'
                }`}
              />
            </div>
          </div>
        )}

        {fixFeedback && (
          <div
            className={`p-3.5 rounded-xl border text-xs flex items-center gap-2 ${
              fixFeedback.ok
                ? 'bg-emerald-500/10 border-emerald-500/25 text-emerald-300'
                : 'bg-amber-500/10 border-amber-500/25 text-amber-200'
            }`}
          >
            {fixFeedback.ok ? (
              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
            ) : (
              <AlertCircle className="w-4 h-4 text-amber-400 shrink-0" />
            )}
            <span>{fixFeedback.message}</span>
          </div>
        )}
      </section>

      {/* Block B: Create & Manage System Restore Points */}
      <section className="bg-white/4 backdrop-blur-xl border border-white/8 rounded-2xl p-5 space-y-5 shadow-[inset_0_1px_0_rgba(255,255,255,0.08)]">
        {/* Create New Restore Point Bar */}
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-3 pb-4 border-b border-white/6">
          <div className="flex-1 flex flex-col sm:flex-row items-stretch sm:items-center gap-2.5">
            <input
              type="text"
              value={descriptionInput}
              onChange={(e) => setDescriptionInput(e.target.value)}
              placeholder={
                lang === 'vi'
                  ? 'Nhập tên điểm khôi phục tùy chọn (VD: Trước khi cài Driver)...'
                  : 'Optional restore point name (e.g., Before Driver Update)...'
              }
              className="flex-1 px-3.5 py-2 rounded-xl bg-white/5 border border-white/10 text-xs text-slate-200 placeholder-slate-500 focus:outline-none focus:border-sky-400/40 transition-colors"
            />
            <button
              type="button"
              onClick={handleCreateRestorePoint}
              disabled={isCreating}
              className="inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-4 py-2 rounded-xl text-xs font-semibold bg-linear-to-b from-sky-400 to-blue-600 hover:from-sky-300 hover:to-blue-500 text-slate-950 shadow-[inset_0_1px_0_rgba(255,255,255,0.4),0_6px_20px_rgba(14,165,233,0.28)] transition-all duration-150 active:scale-98 disabled:opacity-60"
            >
              {isCreating ? (
                <>
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  <span>{lang === 'vi' ? 'Đang tạo...' : 'Creating...'}</span>
                </>
              ) : (
                <>
                  <Plus className="w-3.5 h-3.5" />
                  <span>
                    {lang === 'vi' ? 'Tạo điểm khôi phục ngay' : 'Create Restore Point Now'}
                  </span>
                </>
              )}
            </button>
          </div>

          <button
            type="button"
            onClick={handleOpenSystemRestoreUI}
            className="inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-3.5 py-2 rounded-xl text-xs font-semibold bg-white/8 hover:bg-white/14 text-white border border-white/14 transition-all duration-150 active:scale-98"
          >
            <ExternalLink className="w-3.5 h-3.5 text-sky-400" />
            <span>
              {lang === 'vi' ? 'Mở trình khôi phục Windows' : 'Open Windows Restore'}
            </span>
          </button>
        </div>

        {createFeedback && (
          <div
            className={`p-3.5 rounded-xl border text-xs flex items-center gap-2 ${
              createFeedback.ok
                ? 'bg-emerald-500/10 border-emerald-500/25 text-emerald-300'
                : 'bg-rose-500/10 border-rose-500/25 text-rose-300'
            }`}
          >
            {createFeedback.ok ? (
              <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
            ) : (
              <AlertCircle className="w-4 h-4 text-rose-400 shrink-0" />
            )}
            <span>{createFeedback.message}</span>
          </div>
        )}

        {/* Restore Points List */}
        <div className="space-y-3">
          <div className="flex items-center gap-2 text-xs font-semibold text-white">
            <History className="w-4 h-4 text-sky-400" />
            <span>
              {lang === 'vi' ? 'Danh sách điểm khôi phục hiện có' : 'Existing Restore Points'}
            </span>
            <span className="text-[11px] font-mono px-1.5 py-0.5 rounded-md bg-white/5 text-slate-300 border border-white/8">
              {restorePoints.length}
            </span>
          </div>

          {restorePoints.length === 0 ? (
            <div className="p-8 text-center rounded-xl bg-white/3 border border-white/6 text-xs text-slate-400">
              {lang === 'vi'
                ? 'Chưa có điểm khôi phục nào trên máy (hoặc cần quyền Quản trị viên để đọc).'
                : 'No restore points found yet (or Administrator rights required to read).'}
            </div>
          ) : (
            <div className="grid grid-cols-[repeat(auto-fill,minmax(340px,1fr))] gap-3">
              {restorePoints.map((rp) => (
                <div
                  key={rp.sequence_number}
                  className="p-4 rounded-xl bg-white/3 hover:bg-white/5 border border-white/6 hover:border-white/12 shadow-[inset_0_1px_0_rgba(255,255,255,0.06)] transition-all duration-150 flex flex-col justify-between gap-2.5"
                >
                  <div className="flex items-start justify-between gap-3">
                    <span className="text-[13px] font-semibold text-slate-100 leading-snug">
                      {rp.description}
                    </span>
                    <span className="text-[10px] font-mono px-1.5 py-0.5 rounded-md bg-white/6 text-slate-400 border border-white/8 shrink-0">
                      #{rp.sequence_number}
                    </span>
                  </div>

                  <div className="flex items-center justify-between pt-2 border-t border-white/5 text-[11px] text-slate-400">
                    <span className="inline-flex items-center gap-1.5 font-mono">
                      <Clock className="w-3 h-3 text-slate-500" />
                      <span>{rp.creation_time}</span>
                    </span>
                    <span className="px-2 py-0.5 rounded-md bg-white/5 text-slate-300 border border-white/8">
                      {rp.restore_point_type}
                    </span>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>

      {/* Block C: Compact Quick Fixes Row + Discreet Logs Folder Link */}
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 pt-1">
        <div className="flex flex-wrap items-center gap-2.5">
          <span className="text-xs font-medium text-slate-400 mr-1">
            {lang === 'vi' ? 'Sửa lỗi nhanh:' : 'Quick Fixes:'}
          </span>

          <button
            type="button"
            onClick={() => handleRunQuickFix('restart_explorer')}
            disabled={quickFixLoading !== null}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium bg-white/8 hover:bg-white/14 text-white border border-white/14 transition-all duration-150 active:scale-98 disabled:opacity-50"
          >
            {quickFixLoading === 'restart_explorer' ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin text-sky-400" />
            ) : (
              <RefreshCw className="w-3.5 h-3.5 text-sky-400" />
            )}
            <span>{lang === 'vi' ? 'Khởi động lại Explorer' : 'Restart Explorer'}</span>
          </button>

          <button
            type="button"
            onClick={() => handleRunQuickFix('reset_store')}
            disabled={quickFixLoading !== null}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-medium bg-white/8 hover:bg-white/14 text-white border border-white/14 transition-all duration-150 active:scale-98 disabled:opacity-50"
          >
            {quickFixLoading === 'reset_store' ? (
              <Loader2 className="w-3.5 h-3.5 animate-spin text-sky-400" />
            ) : (
              <ShoppingBag className="w-3.5 h-3.5 text-sky-400" />
            )}
            <span>{lang === 'vi' ? 'Làm mới cache Store' : 'Reset Store Cache'}</span>
          </button>

          {quickFixMessage && (
            <span className="text-xs text-sky-300 inline-flex items-center gap-1.5 ml-1">
              <CheckCircle2 className="w-3.5 h-3.5 text-sky-400 shrink-0" />
              <span>{quickFixMessage}</span>
            </span>
          )}
        </div>

        {/* Discreet Open Logs Folder Link */}
        <button
          type="button"
          onClick={handleOpenLogsFolder}
          className="inline-flex items-center gap-1.5 text-xs text-slate-400 hover:text-slate-200 transition-colors self-end sm:self-auto shrink-0"
        >
          <FolderOpen className="w-3.5 h-3.5" />
          <span className="hover:underline underline-offset-4">
            {lang === 'vi' ? 'Mở thư mục nhật ký' : 'Open Logs Folder'}
          </span>
        </button>
      </div>
    </div>
  );
};

import React, { useState, useEffect, useCallback } from 'react';
import { createPortal } from 'react-dom';
import { invoke } from '@tauri-apps/api/core';
import {
  ShieldAlert,
  History,
  Plus,
  ExternalLink,
  CheckCircle2,
  AlertCircle,
  Loader2,
  Clock,
} from 'lucide-react';
import type {
  RestorePointStatus,
  FixRestoreResult,
  RestorePointEntry,
  Language,
} from '../types';

const DEFAULT_RESTORE_POINT_NAME = 'Meya Debloat Restore Point';

const formatRestorePointType = (rawType: string, lang: Language): string => {
  const normalized = rawType.trim().toLowerCase();
  const isVi = lang === 'vi';

  switch (normalized) {
    case '0':
    case 'cài đặt ứng dụng':
    case 'application install':
    case 'application_install':
      return isVi ? 'Cài đặt ứng dụng' : 'Application Install';
    case '1':
    case 'gỡ cài đặt':
    case 'gỡ ứng dụng':
    case 'application uninstall':
    case 'application_uninstall':
      return isVi ? 'Gỡ ứng dụng' : 'Application Uninstall';
    case '10':
    case 'cài driver':
    case 'cài đặt driver':
    case 'device driver install':
    case 'device_driver_install':
      return isVi ? 'Cài đặt Driver' : 'Device Driver Install';
    case '12':
    case 'thay đổi cấu hình':
    case 'modify settings':
    case 'modify_settings':
      return isVi ? 'Thay đổi cấu hình' : 'Modify Settings';
    case '13':
    case 'thao tác bị hủy':
    case 'hủy cài đặt':
    case 'cancelled operation':
    case 'cancelled_operation':
      return isVi ? 'Hủy cài đặt' : 'Cancelled Operation';
    case 'hệ thống':
    case 'system':
      return isVi ? 'Hệ thống' : 'System';
    case 'khác':
    case 'other':
      return isVi ? 'Khác' : 'Other';
    default:
      if (/^\d+$/.test(normalized)) {
        return isVi ? 'Hệ thống' : 'System';
      }
      return rawType;
  }
};

interface RestoreViewProps {
  lang: Language;
  isAdmin: boolean;
  onOpenAdminModal: () => void;
}

export const RestoreView: React.FC<RestoreViewProps> = ({
  lang,
  isAdmin,
  onOpenAdminModal,
}) => {
  const [status, setStatus] = useState<RestorePointStatus | null>(null);
  const [restorePoints, setRestorePoints] = useState<RestorePointEntry[]>([]);
  const [isUnavailable, setIsUnavailable] = useState(false);

  const [descriptionInput, setDescriptionInput] = useState('');
  const [isCreating, setIsCreating] = useState(false);
  const [createFeedback, setCreateFeedback] = useState<{
    ok: boolean;
    message: string;
  } | null>(null);

  const [showRepairModal, setShowRepairModal] = useState(false);
  const [isRepairing, setIsRepairing] = useState(false);

  const loadRestoreData = useCallback(async () => {
    try {
      const [st, points] = await Promise.all([
        invoke<RestorePointStatus>('check_restore_point_status'),
        invoke<RestorePointEntry[]>('list_restore_points'),
      ]);
      setStatus(st);
      setRestorePoints(points);
      setIsUnavailable(!st.rstrui_exists || !st.srclient_exists);
    } catch (err) {
      console.warn('RestoreView IPC fallback (browser preview):', err);
      setStatus({
        rstrui_exists: true,
        srclient_exists: true,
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
      setIsUnavailable(false);
      setRestorePoints([
        {
          sequence_number: 12,
          description: DEFAULT_RESTORE_POINT_NAME,
          creation_time: '2026-11-26 14:20:00',
          restore_point_type: 'Thay đổi cấu hình',
        },
      ]);
    }
  }, []);

  useEffect(() => {
    queueMicrotask(() => {
      loadRestoreData();
    });
  }, [loadRestoreData]);

  const executeCreateRestorePoint = async (targetName: string) => {
    const msg = await invoke<string>('create_restore_point_manual', {
      description: targetName,
    });
    setCreateFeedback({
      ok: true,
      message:
        lang === 'vi'
          ? msg
          : `Successfully created restore point: '${targetName}'.`,
    });
    setDescriptionInput('');
    await loadRestoreData();
  };

  const handleCreateRestorePoint = async () => {
    if (isUnavailable) return;

    if (!isAdmin) {
      onOpenAdminModal();
      return;
    }

    const targetName = descriptionInput.trim() || DEFAULT_RESTORE_POINT_NAME;
    setIsCreating(true);
    setCreateFeedback(null);

    try {
      let currentStatus = status;
      try {
        currentStatus = await invoke<RestorePointStatus>('check_restore_point_status');
        setStatus(currentStatus);
      } catch {
        // Ignore in browser preview mode
      }

      if (currentStatus && (!currentStatus.rstrui_exists || !currentStatus.srclient_exists)) {
        setIsUnavailable(true);
        return;
      }

      if (currentStatus && !currentStatus.is_healthy) {
        setShowRepairModal(true);
        return;
      }

      await executeCreateRestorePoint(targetName);
    } catch {
      try {
        const latest = await invoke<RestorePointStatus>('check_restore_point_status');
        setStatus(latest);
        if (!latest.rstrui_exists || !latest.srclient_exists) {
          setIsUnavailable(true);
          return;
        }
        setShowRepairModal(true);
      } catch {
        setShowRepairModal(true);
      }
    } finally {
      setIsCreating(false);
    }
  };

  const handleConfirmAutoRepair = async () => {
    if (!isAdmin) {
      setShowRepairModal(false);
      onOpenAdminModal();
      return;
    }

    const targetName = descriptionInput.trim() || DEFAULT_RESTORE_POINT_NAME;
    setIsRepairing(true);
    setCreateFeedback(null);

    try {
      const res = await invoke<FixRestoreResult>('fix_restore_point_issues');
      setStatus(res.status);

      if (
        !res.success ||
        res.rstrui_missing ||
        !res.status.rstrui_exists ||
        !res.status.srclient_exists
      ) {
        setIsUnavailable(true);
        setShowRepairModal(false);
        return;
      }

      await executeCreateRestorePoint(targetName);
      setShowRepairModal(false);
    } catch {
      setIsUnavailable(true);
      setShowRepairModal(false);
    } finally {
      setIsRepairing(false);
    }
  };

  const handleOpenSystemRestoreUI = async () => {
    if (isUnavailable) return;
    setCreateFeedback(null);
    try {
      await invoke('open_system_restore_ui');
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : String(err);
      setCreateFeedback({ ok: false, message: msg });
    }
  };

  return (
    <div className="w-full px-5 lg:px-7 space-y-6">
      {/* Minimalist Hero Header */}
      <div className="space-y-1">
        <h1 className="text-2xl font-semibold tracking-tight text-white">
          {lang === 'vi' ? 'Khôi phục & bảo vệ hệ thống' : 'System Restore & Protection'}
        </h1>
        <p className="text-sm text-zinc-400 max-w-2xl">
          {lang === 'vi'
            ? 'Tạo và quản lý các điểm khôi phục hệ thống Windows an toàn trước khi tinh chỉnh'
            : 'Create and manage Windows system restore points safely before making changes'}
        </p>
      </div>

      {/* Create & Manage System Restore Points */}
      <section className="bg-[#111216]/90 backdrop-blur-xl border border-white/7 rounded-2xl p-5 space-y-5 shadow-[inset_0_1px_0_rgba(255,255,255,0.05)]">
        {isUnavailable && (
          <div className="p-3.5 rounded-xl bg-white/4 border border-white/10 text-xs text-zinc-300 flex items-center gap-2.5">
            <AlertCircle className="w-4 h-4 text-zinc-400 shrink-0" />
            <span>
              {lang === 'vi'
                ? 'Tính năng Khôi phục không hoạt động trên phiên bản Windows này do thiếu thành phần hệ thống.'
                : 'System Restore is unavailable on this Windows build due to missing system components.'}
            </span>
          </div>
        )}

        {/* Create New Restore Point Bar */}
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-3 pb-4 border-b border-white/7">
          <div className="flex-1 flex flex-col sm:flex-row items-stretch sm:items-center gap-2.5">
            <input
              type="text"
              value={descriptionInput}
              onChange={(e) => setDescriptionInput(e.target.value)}
              disabled={isUnavailable || isCreating || isRepairing}
              placeholder={
                lang === 'vi'
                  ? 'Nhập tên điểm khôi phục (mặc định: Meya Debloat Restore Point)...'
                  : 'Restore point name (default: Meya Debloat Restore Point)...'
              }
              className="flex-1 px-3.5 py-2 rounded-xl bg-white/4 border border-white/8 text-xs text-zinc-200 placeholder-zinc-500 focus:outline-none focus:border-white/25 motion-interactive disabled:opacity-45 disabled:cursor-not-allowed"
            />
            <button
              type="button"
              onClick={handleCreateRestorePoint}
              disabled={isUnavailable || isCreating || isRepairing}
              className={`inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-4 py-2 rounded-xl text-xs font-semibold motion-interactive ${
                isUnavailable || isCreating || isRepairing
                  ? 'bg-white/5 text-zinc-500 border border-white/7 cursor-not-allowed'
                  : 'bg-linear-to-b from-[#38BDF8] to-[#0284C7] hover:from-[#52C7FA] hover:to-[#0393DC] text-zinc-950 shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_2px_10px_rgba(2,132,199,0.22)] cursor-pointer active:scale-98'
              }`}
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
            disabled={isUnavailable}
            className="inline-flex items-center justify-center gap-2 whitespace-nowrap shrink-0 px-3.5 py-2 rounded-xl text-xs font-semibold bg-white/5 hover:bg-white/9 text-zinc-200 hover:text-white border border-white/8 hover:border-white/14 cursor-pointer motion-interactive active:scale-98 disabled:opacity-45 disabled:cursor-not-allowed disabled:active:scale-100"
          >
            <ExternalLink className="w-3.5 h-3.5 text-zinc-400" />
            <span>
              {lang === 'vi' ? 'Mở trình khôi phục Windows' : 'Open Windows Restore'}
            </span>
          </button>
        </div>

        {createFeedback && (
          <div
            className={`p-3.5 rounded-xl border text-xs flex items-center gap-2 animate-panel-slide-up ${
              createFeedback.ok
                ? 'bg-emerald-500/8 border-emerald-500/20 text-emerald-300'
                : 'bg-rose-500/8 border-rose-500/20 text-rose-300'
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
            <History className="w-4 h-4 text-zinc-400" />
            <span>
              {lang === 'vi' ? 'Danh sách điểm khôi phục hiện có' : 'Existing Restore Points'}
            </span>
            <span className="text-[11px] font-mono px-1.5 py-0.5 rounded-md bg-white/5 text-zinc-300 border border-white/8">
              {restorePoints.length}
            </span>
          </div>

          {restorePoints.length === 0 ? (
            <div className="p-8 text-center rounded-xl bg-white/3 border border-white/7 text-xs text-zinc-400">
              {lang === 'vi'
                ? 'Chưa có điểm khôi phục nào trên máy (hoặc cần quyền Quản trị viên để đọc).'
                : 'No restore points found yet (or Administrator rights required to read).'}
            </div>
          ) : (
            <div className="grid grid-cols-[repeat(auto-fill,minmax(340px,1fr))] gap-3">
              {restorePoints.map((rp) => (
                <div
                  key={rp.sequence_number}
                  className="p-4 rounded-xl bg-white/3 hover:bg-white/5 border border-white/7 hover:border-white/14 shadow-[inset_0_1px_0_rgba(255,255,255,0.04)] motion-interactive flex flex-col justify-between gap-2.5"
                >
                  <div className="flex items-start justify-between gap-3">
                    <span className="text-[13px] font-semibold text-zinc-100 leading-snug">
                      {rp.description}
                    </span>
                    <span className="text-[10px] font-mono px-1.5 py-0.5 rounded-md bg-white/6 text-zinc-400 border border-white/8 shrink-0">
                      #{rp.sequence_number}
                    </span>
                  </div>

                  <div className="flex items-center justify-between pt-2 border-t border-white/6 text-[11px] text-zinc-400">
                    <span className="inline-flex items-center gap-1.5 font-mono">
                      <Clock className="w-3 h-3 text-zinc-500" />
                      <span>{rp.creation_time}</span>
                    </span>
                    <span className="px-2 py-0.5 rounded-md bg-white/5 text-zinc-300 border border-white/8">
                      {formatRestorePointType(rp.restore_point_type, lang)}
                    </span>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </section>

      {/* On-Demand Contextual Repair Modal */}
      {showRepairModal &&
        createPortal(
          <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/75 backdrop-blur-md animate-fade-in">
            <div className="bg-[#111216]/95 backdrop-blur-2xl border border-white/10 rounded-2xl w-full max-w-md p-6 shadow-[inset_0_1px_0_rgba(255,255,255,0.08),0_24px_60px_rgba(0,0,0,0.8)] space-y-5 animate-modal-spring">
              <div className="flex items-start gap-3.5">
                <div className="p-2.5 rounded-xl bg-white/5 border border-white/8 text-zinc-300 shrink-0">
                  <ShieldAlert className="w-5 h-5" />
                </div>
                <div className="space-y-1.5">
                  <h3 className="text-base font-semibold text-white tracking-tight">
                    {lang === 'vi'
                      ? 'Không thể tạo điểm khôi phục'
                      : 'Unable to Create Restore Point'}
                  </h3>
                  <p className="text-xs text-zinc-400 leading-relaxed">
                    {lang === 'vi'
                      ? 'Tính năng System Restore trên máy đang bị tắt hoặc bị chặn bởi cấu hình Windows. Bạn có muốn Meya Debloat tự động khắc phục ngay không?'
                      : 'System Restore is currently disabled or blocked by Windows configuration. Would you like Meya Debloat to repair it automatically now?'}
                  </p>
                </div>
              </div>

              <div className="flex flex-col-reverse sm:flex-row items-center justify-end gap-2.5 pt-1">
                <button
                  type="button"
                  onClick={() => setShowRepairModal(false)}
                  disabled={isRepairing}
                  className="w-full sm:w-auto px-4 py-2.5 rounded-xl text-xs font-medium bg-white/5 hover:bg-white/9 text-zinc-300 hover:text-white border border-white/10 cursor-pointer motion-interactive active:scale-98 disabled:opacity-50 disabled:cursor-not-allowed disabled:active:scale-100"
                >
                  {lang === 'vi' ? 'Không' : 'No'}
                </button>
                <button
                  type="button"
                  onClick={handleConfirmAutoRepair}
                  disabled={isRepairing}
                  className="w-full sm:w-auto inline-flex items-center justify-center gap-2 px-4 py-2.5 rounded-xl text-xs font-semibold bg-linear-to-b from-[#38BDF8] to-[#0284C7] hover:from-[#52C7FA] hover:to-[#0393DC] text-zinc-950 shadow-[inset_0_1px_0_rgba(255,255,255,0.35),0_2px_10px_rgba(2,132,199,0.22)] cursor-pointer motion-interactive active:scale-98 disabled:opacity-60 disabled:cursor-not-allowed disabled:active:scale-100"
                >
                  {isRepairing ? (
                    <>
                      <Loader2 className="w-3.5 h-3.5 animate-spin" />
                      <span>{lang === 'vi' ? 'Đang tự động sửa...' : 'Repairing...'}</span>
                    </>
                  ) : (
                    <span>
                      {lang === 'vi' ? 'Có, tự động sửa lỗi' : 'Yes, Auto-Repair'}
                    </span>
                  )}
                </button>
              </div>
            </div>
          </div>,
          document.body
        )}
    </div>
  );
};

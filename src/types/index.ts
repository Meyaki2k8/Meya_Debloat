export type SafetyLevel = 'Safe' | 'Recommended' | 'Optional';
export type OsFamily = 'win10' | 'win11';
export type OsTarget = 'all' | 'win10' | 'win11';

export interface RecommendedPreset {
  preset_name: string;
  explanation_vi: string;
  explanation_en: string;
  recommended_item_ids: string[];
  disable_sysmain_recommended: boolean;
  disable_wsearch_recommended: boolean;
}

export interface SystemInfo {
  os_family: OsFamily;
  edition: string;
  edition_raw: string;
  product_name: string;
  display_version: string;
  build_number: string;
  ubr: number;
  full_build: string;
  ram_gb: number;
  drive_type: string;
  chassis_type: string;
  recommended_preset: RecommendedPreset;
}

export interface DebloatItem {
  id: string;
  module_id: string;
  os_target: OsTarget;
  name_vi: string;
  name_en: string;
  description_vi: string;
  description_en: string;
  safety_level: SafetyLevel;
  default_enabled: boolean;
  target_type: 'Appx' | 'Registry' | 'Service' | 'ScheduledTask' | 'Command' | string;
  technical_details: string;
}

export interface DebloatModule {
  id: string;
  os_target: OsTarget;
  name_vi: string;
  name_en: string;
  description_vi: string;
  description_en: string;
  icon: string;
  items: DebloatItem[];
}

export interface ProgressUpdate {
  percentage: number;
  step_name_vi: string;
  step_name_en: string;
  is_completed: boolean;
  error?: string | null;
}

export interface ExecutionResult {
  success: boolean;
  dry_run: boolean;
  total_items_processed: number;
  backup_file_created?: string | null;
  restore_point_created: boolean;
  message_vi: string;
  message_en: string;
}

export interface AppxPackageInfo {
  name: string;
  display_name: string;
  package_full_name: string;
  is_removable: boolean;
  is_recommended: boolean;
}

export interface CleanerCategory {
  id: string;
  name_vi: string;
  name_en: string;
  description_vi: string;
  description_en: string;
  total_size_bytes: number;
  file_count: number;
  paths: string[];
}

export interface CleanResult {
  success: boolean;
  dry_run: boolean;
  bytes_cleaned: number;
  files_cleaned: number;
  failed_count: number;
  message_vi: string;
  message_en: string;
}

export interface StartupItem {
  id: string;
  name: string;
  command: string;
  location: string;
  enabled: boolean;
  scope: string;
}

export interface RestorePointStatus {
  rstrui_exists: boolean;
  srclient_exists: boolean;
  policy_blocked: boolean;
  policy_disable_sr: boolean;
  policy_disable_config: boolean;
  vss_start_type: number | null;
  vss_disabled: boolean;
  swprv_start_type: number | null;
  swprv_disabled: boolean;
  system_protection_enabled: boolean;
  is_healthy: boolean;
  summary_vi: string;
  summary_en: string;
}

export interface FixRestoreResult {
  success: boolean;
  rstrui_missing: boolean;
  status: RestorePointStatus;
  message_vi: string;
  message_en: string;
}

export interface RestorePointEntry {
  sequence_number: number;
  description: string;
  creation_time: string;
  restore_point_type: string;
}

export interface WingetStatus {
  available: boolean;
  version?: string | null;
  message_vi: string;
  message_en: string;
}

export interface CatalogApp {
  id: string;
  category_id: string;
  category_vi: string;
  category_en: string;
  name_vi: string;
  name_en: string;
  description_vi: string;
  description_en: string;
  publisher: string;
  winget_ids: string[];
  is_bundle: boolean;
}

export type InstallItemStatus = 'installed' | 'already_installed' | 'failed';

export interface AppInstallResult {
  app_id: string;
  name_vi: string;
  name_en: string;
  status: InstallItemStatus;
  message_vi: string;
  message_en: string;
}

export interface InstalledWin32App {
  id: string;
  name: string;
  publisher?: string | null;
  version?: string | null;
  install_date?: string | null;
  estimated_size_kb?: number | null;
  uninstall_string: string;
  quiet_uninstall_string?: string | null;
  source: string;
  is_system_runtime: boolean;
}

export type NavigationTab = 'debloat' | 'apps' | 'cleaner' | 'startup' | 'restore';

export type Language = 'vi' | 'en';

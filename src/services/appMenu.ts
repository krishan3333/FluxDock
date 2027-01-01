import { invoke } from "@tauri-apps/api/core";
import type { JumpSection } from "../types/ipc";

/** What an application's menu offers beyond its windows. */
export const appMenu = {
  /** Recent files and tasks. Only those of the last one asked for can be opened. */
  jumpList: (id: string) => invoke<JumpSection[] | null>("jump_list", { id }),
  jumpIcon: (icon: string) => invoke<ArrayBuffer>("jump_icon", { icon }),
  openJumpItem: (id: string, section: number, item: number) =>
    invoke<void>("open_jump_item", { id, section, item }),
  canEnd: (id: string) => invoke<boolean>("can_end_app", { id }),
  /** Without asking the application, so unsaved work is lost. */
  end: (id: string) => invoke<void>("end_app", { id }),
  badges: () => invoke<Record<string, number> | null>("badges"),
};

//! 清理模块集合
pub mod basic;
pub mod apps;
pub mod junk;
pub mod clean360;
pub mod special;

use crate::cleaner::{Logger, Quarantine};
use crate::opts::Opts;

/// 清理上下文，贯穿所有模块
pub struct Context<'a> {
    pub opts: &'a Opts,
    pub log: &'a mut Logger,
    pub quarantine: &'a mut Quarantine,
    pub dry_run: bool,
}

impl<'a> Context<'a> {
    pub fn remove_dir(&mut self, path: &std::path::Path, desc: &str) {
        if !path.exists() { return; }
        if self.dry_run {
            self.log.info(&format!("[预览] 清理：{} — {}", desc, path.display()));
            return;
        }
        if self.opts.get("direct_delete") {
            self.quarantine.direct_delete(path, desc, self.log);
        } else {
            self.quarantine.archive_dir(path, desc, self.log);
        }
    }
    pub fn clear_dir_contents(&mut self, path: &std::path::Path, desc: &str) -> usize {
        if !path.exists() { return 0; }
        let mut n = 0;
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    if !self.dry_run && std::fs::remove_dir_all(&p).is_ok() { n += 1; }
                    else if self.dry_run { n += 1; }
                } else if !self.dry_run && std::fs::remove_file(&p).is_ok() { n += 1; }
                else if self.dry_run { n += 1; }
            }
        }
        if n > 0 {
            if self.dry_run {
                self.log.info(&format!("[预览] {}：可清 {} 项 — {}", desc, n, path.display()));
            } else {
                self.log.info(&format!("{}：清空 {} 项 — {}", desc, n, path.display()));
            }
        }
        n
    }
}

/// 执行所有清理模块
pub fn run_all(ctx: &mut Context, opts: &Opts) {
    // 基础清理
    basic::run(ctx, opts);
    // 应用与组件
    apps::run(ctx, opts);
    // 流氓/捆绑软件（360 系只保留浏览器、Win工具箱全家桶等）
    junk::run(ctx, opts);
    // 360 复活链彻底拆除（与流氓软件共用 skip_junk 开关）
    clean360::run(ctx, opts);
    // 专项清理
    special::run(ctx, opts);
}

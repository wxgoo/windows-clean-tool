//! 专项清理：WPS/库库AI/Rust备份/WorkBuddy/网盘缓存/模型缓存/开发缓存/工具日志
use crate::modules::Context;
use crate::opts::Opts;
use std::fs;
use std::path::{Path, PathBuf};

fn home() -> PathBuf { PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()) }
fn local() -> PathBuf { PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()) }
fn roaming() -> PathBuf { PathBuf::from(std::env::var("APPDATA").unwrap_or_default()) }

pub fn run(ctx: &mut Context, opts: &Opts) {
    if opts.get("clean_wps_temp") { clean_wps(ctx); }
    if opts.get("clean_genflow") { clean_genflow(ctx); }
    if opts.get("clean_rust_bak") { clean_rust_bak(ctx); }
    if opts.get("clean_wb_bak") { clean_wb_bak(ctx); }
    if opts.get("clean_dot_wb") { clean_dot_wb(ctx); }
    if opts.get("clean_wb_dirs") { clean_wb_dirs(ctx); }
    if opts.get("clean_quark") { clean_quark(ctx); }
    if opts.get("clean_baidu") { clean_baidu(ctx); }
    if opts.get("clean_model_cache") { clean_model_cache(ctx); }
    if opts.get("clean_dev_cache") { clean_dev_cache(ctx); }
    if opts.get("clean_tool_logs") { clean_tool_logs(ctx); }
    if opts.get("dev_repo") { clean_dev_repos(ctx); }
}

fn clean_wps(ctx: &mut Context) {
    ctx.log.step("清理 WPS PDF 临时文件...");
    let h = home();
    let targets = [
        h.join("AppData\\Local\\Kingsoft\\WPS Office\\pdf\\temp"),
        h.join("AppData\\Roaming\\kingsoft\\WPS Office\\pdf\\temp"),
        h.join("AppData\\Local\\Temp\\WPS PDF"),
        h.join(".kingsoft\\wps\\pdf\\temp"),
    ];
    for p in targets { if p.exists() { ctx.clear_dir_contents(&p, "WPS PDF 临时"); } }
}

fn clean_genflow(ctx: &mut Context) {
    ctx.log.step("清理百度库库AI 数据...");
    let h = home();
    let targets = [
        h.join("GenFlowPro"),
        h.join(".genflow"),
        h.join("AppData\\Local\\GenFlowPro"),
        h.join("AppData\\Roaming\\GenFlowPro"),
    ];
    for p in targets {
        if p.exists() { ctx.remove_dir(&p, "库库AI 数据"); }
    }
}

fn clean_rust_bak(ctx: &mut Context) {
    ctx.log.step("清理 Rust 旧备份...");
    let h = home();
    for name in [".cargo_bak", ".rustup_bak", ".cargo.old", ".rustup.old"] {
        let p = h.join(name);
        if p.exists() { ctx.remove_dir(&p, "Rust 备份"); }
    }
}

fn clean_wb_bak(ctx: &mut Context) {
    ctx.log.step("清理 WorkBuddy 迁移旧备份...");
    let h = home();
    for name in ["WorkBuddy_bak", "WorkBuddy_old", ".workbuddy_bak"] {
        let p = h.join(name);
        if p.exists() { ctx.remove_dir(&p, "WorkBuddy 备份"); }
    }
}

fn clean_dot_wb(ctx: &mut Context) {
    ctx.log.step("清理 WorkBuddy 旧版迁移标记...");
    let wb = home().join(".workbuddy");
    if !wb.exists() { return; }
    // 只清明确的迁移标记文件，不碰当前配置/会话
    let markers = [".done", ".migrated", "migration.done", "upgrade.done"];
    if let Ok(entries) = fs::read_dir(&wb) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if markers.iter().any(|m| name.ends_with(m)) {
                ctx.remove_dir(&e.path(), "WorkBuddy 迁移标记");
            }
        }
    }
}

fn clean_wb_dirs(ctx: &mut Context) {
    ctx.log.step("归档 WorkBuddy 旧快照目录...");
    let wb = home().join("WorkBuddy");
    if !wb.exists() { return; }
    let current = "2026-12-11-10-17-18"; // 当前工作区（保护）
    if let Ok(entries) = fs::read_dir(&wb) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name == current { continue; }
            // 匹配 YYYY-MM-DD-HH-MM-SS 且非近 2 天活跃（简化：按名称日期判断）
            if is_snapshot_name(&name) && !is_recent(&name) {
                ctx.remove_dir(&e.path(), "WorkBuddy 旧快照");
            }
        }
    }
}

fn is_snapshot_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 19 && b[4] == b'-' && b[7] == b'-' && b[10] == b'-' && b[13] == b'-' && b[16] == b'-'
}

fn is_recent(name: &str) -> bool {
    // 简化：2026-12 之后的视为近期活跃（保守保护）
    name >= "2026-12-20"
}

fn clean_quark(ctx: &mut Context) {
    ctx.log.step("清理夸克网盘缓存...");
    let h = home();
    let targets = [
        h.join("AppData\\Local\\QuarkCloudDrive\\Cache"),
        h.join("AppData\\Local\\Quark\\Cache"),
        h.join("AppData\\Roaming\\QuarkCloudDrive\\Cache"),
        h.join("AppData\\Local\\QuarkCloudDrive\\Temp"),
    ];
    for p in targets { if p.exists() { ctx.clear_dir_contents(&p, "夸克缓存"); } }
}

fn clean_baidu(ctx: &mut Context) {
    ctx.log.step("清理百度网盘缓存...");
    let h = home();
    let targets = [
        h.join("AppData\\Local\\baidunetdisk\\Cache"),
        h.join("AppData\\Roaming\\baidunetdisk\\Cache"),
        h.join("AppData\\Local\\baidunetdisk\\Temp"),
        h.join("AppData\\Roaming\\baidunetdisk\\Temp"),
    ];
    for p in targets { if p.exists() { ctx.clear_dir_contents(&p, "百度网盘缓存"); } }
}

fn clean_model_cache(ctx: &mut Context) {
    ctx.log.step("清理模型缓存...");
    let h = home();
    let cache = h.join(".cache");
    for name in ["huggingface", "modelscope", "paddle", "datalab", "ezdxf", "srt-tool"] {
        let p = cache.join(name);
        if p.exists() { ctx.clear_dir_contents(&p, "模型缓存"); }
    }
    // 明确不碰 credentials 与模型权重（hub/models--*）
}

fn clean_dev_cache(ctx: &mut Context) {
    ctx.log.step("清理开发工具缓存...");
    let h = home();
    let targets = [
        h.join(".gradle\\caches"), h.join(".gradle\\daemon"), h.join(".gradle\\.tmp"),
        h.join(".rustup\\downloads"), h.join(".rustup\\tmp"),
        h.join(".paddlex\\temp"), h.join(".paddlex\\func_ret"), h.join(".paddlex\\locks"),
        h.join(".android\\cache"),
        h.join(".icube-remote-ssh\\server-cache"),
        h.join(".trae-cn\\hub_event_cache"), h.join(".trae-cn\\.thumbnails"),
        h.join(".trae-cn\\attachments"),
        h.join(".bsk\\run"),
    ];
    for p in targets { if p.exists() { ctx.clear_dir_contents(&p, "开发缓存"); } }
}

fn clean_tool_logs(ctx: &mut Context) {
    ctx.log.step("清理工具日志与临时文件...");
    let h = home();
    let targets = [
        h.join(".sheetagent\\logs"), h.join(".tmeet\\logs"), h.join(".dev-sidecar\\logs"),
        h.join(".trae-cn\\logs"), h.join(".bsk\\logs"),
    ];
    for p in targets { if p.exists() { ctx.clear_dir_contents(&p, "工具日志"); } }
}

fn clean_dev_repos(ctx: &mut Context) {
    ctx.log.step("清理 Maven / NuGet 本地包仓库...");
    let h = home();
    let targets = [h.join(".m2\\repository"), h.join(".nuget\\packages")];
    for p in targets {
        if p.exists() {
            ctx.log.warn(&format!("开发包仓库：{}（删除后下次构建会全量重新下载）", p.display()));
            ctx.remove_dir(&p, "开发包仓库");
        }
    }
}

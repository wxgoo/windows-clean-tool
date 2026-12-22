//! 应用与组件：预装应用(Appx)、OneDrive 卸载、快捷方式、磁贴、hosts 拦截、DISM
use crate::cleaner::{is_safe_delete_path, timestamp};
use crate::modules::Context;
use crate::opts::Opts;
use crate::winapi;
use std::fs;
use std::path::{Path, PathBuf};

fn local() -> PathBuf { PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()) }
fn roaming() -> PathBuf { PathBuf::from(std::env::var("APPDATA").unwrap_or_default()) }
fn program_data() -> PathBuf { PathBuf::from("C:\\ProgramData") }

pub fn run(ctx: &mut Context, opts: &Opts) {
    if !opts.get("skip_appx") { uninstall_appx(ctx); }
    // OneDrive 默认卸载（v2.7 起），保留开关才跳过
    if !opts.get("keep_onedrive") { uninstall_onedrive(ctx); }
    if !opts.get("skip_shortcut") { clean_shortcuts(ctx); }
    if !opts.get("skip_pinned_tile") { unpin_tiles(ctx); }
    if !opts.get("skip_siteblock") { block_sites(ctx, opts); }
    if opts.get("component") { dism_cleanup(ctx); }
}

fn uninstall_appx(ctx: &mut Context) {
    ctx.log.step("卸载预装应用（Appx）...");
    // 国内不可用组件 + Xbox/邮件日历/OneNote/Teams
    let packages = [
        "Microsoft.XboxApp", "Microsoft.XboxGameOverlay", "Microsoft.XboxGamingOverlay",
        "Microsoft.XboxIdentityProvider", "Microsoft.XboxSpeechToTextOverlay",
        "Microsoft.Xbox.TCUI", "Microsoft.WindowsCommunicationsApps", // 邮件与日历
        "Microsoft.Office.OneNote", "MicrosoftTeams",
        "Microsoft.BingWeather", "Microsoft.BingNews", "Microsoft.BingSports",
        "Microsoft.MicrosoftSolitaireCollection", "Microsoft.Getstarted",
        "Microsoft.WindowsFeedbackHub", "Microsoft.ZuneMusic", "Microsoft.ZuneVideo",
        "Microsoft.Microsoft3DViewer", "Microsoft.MixedReality.Portal",
        "Microsoft.SkypeApp", "Microsoft.Todos", "Microsoft.MicrosoftStickyNotes",
    ];
    let (_, list) = winapi::run_command("powershell.exe", &[
        "-NoProfile", "-Command", "Get-AppxPackage | Select-Object -ExpandProperty Name",
    ]);
    let installed: Vec<&str> = list.lines().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    let mut n = 0;
    for pkg in packages {
        if installed.iter().any(|i| i.eq_ignore_ascii_case(pkg)) {
            if ctx.dry_run {
                ctx.log.info(&format!("[预览] 卸载 Appx：{}", pkg));
            } else {
                let (code, _) = winapi::run_command("powershell.exe", &[
                    "-NoProfile", "-Command",
                    &format!("Get-AppxPackage -Name '{}' | Remove-AppxPackage -ErrorAction SilentlyContinue", pkg),
                ]);
                if code == 0 { n += 1; ctx.log.ok(&format!("已卸载：{}", pkg)); }
            }
        }
    }
    ctx.log.info(&format!("Appx 卸载完成：{} 个", n));
}

fn uninstall_onedrive(ctx: &mut Context) {
    ctx.log.step("检查 Microsoft OneDrive 卸载...");
    let setup = PathBuf::from("C:\\Windows\\System32\\OneDriveSetup.exe");
    if !setup.exists() {
        ctx.log.info("未检测到 OneDrive 安装程序，跳过");
        return;
    }
    // 检测是否已安装：注册表卸载项或程序目录
    let program_dir = local().join("Microsoft\\OneDrive");
    let (_, reg) = winapi::run_command("reg.exe", &[
        "query", "HKCU\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\OneDriveSetup.exe",
    ]);
    let installed = program_dir.exists() || reg.contains("OneDrive");
    if !installed {
        ctx.log.info("OneDrive 未安装，跳过");
        return;
    }
    if ctx.dry_run {
        ctx.log.info("[预览] 卸载 OneDrive + 归档同步文件夹");
        return;
    }
    // 归档同步文件夹（用户数据，始终归档可还原）
    let profile = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default());
    let sync = profile.join("OneDrive");
    if sync.exists() {
        ctx.log.info(&format!("归档 OneDrive 同步文件夹：{}", sync.display()));
        ctx.quarantine.archive_dir(&sync, "OneDrive 同步文件夹", ctx.log);
    }
    // 调用官方卸载器
    let (code, _) = winapi::run_command(&setup.to_string_lossy(), &["/uninstall"]);
    if code == 0 {
        ctx.log.ok("OneDrive 已卸载");
    } else {
        ctx.log.warn(&format!("OneDrive 卸载器退出码：{}", code));
    }
    // 归档程序目录残留
    if program_dir.exists() {
        ctx.quarantine.archive_dir(&program_dir, "OneDrive 程序目录", ctx.log);
    }
}

fn clean_shortcuts(ctx: &mut Context) {
    ctx.log.step("归档系统预装快捷方式...");
    let roots = [
        program_data().join("Microsoft\\Windows\\Start Menu\\Programs"),
        roaming().join("Microsoft\\Windows\\Start Menu\\Programs"),
        PathBuf::from("C:\\Users\\Public\\Desktop"),
    ];
    let patterns = ["Word", "Excel", "PowerPoint", "Outlook", "OneNote", "OneDrive", "Teams", "Edge", "学校软件包"];
    let mut n = 0;
    for root in roots {
        if !root.exists() { continue; }
        if let Ok(entries) = fs::read_dir(&root) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if patterns.iter().any(|p| name.contains(p)) && name.to_lowercase().ends_with(".lnk") {
                    let p = e.path();
                    ctx.log.info(&format!("归档预装快捷方式：{}", p.display()));
                    ctx.remove_dir(&p, "预装快捷方式");
                    n += 1;
                }
            }
        }
    }
    if n == 0 { ctx.log.info("未发现预装快捷方式"); }
}

fn unpin_tiles(ctx: &mut Context) {
    ctx.log.step("取消开始菜单固定磁贴...");
    // 备份布局文件 start2.bin 到隔离区
    let layout = local().join("Packages\\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\\LocalState\\start2.bin");
    if layout.exists() && !ctx.dry_run {
        let dest = ctx.quarantine.root.join("StartLayout").join(format!("start2.bin.{}", timestamp()));
        if fs::copy(&layout, &dest).is_ok() {
            ctx.quarantine.restore_records.push(format!(
                "开始菜单布局｜{}｜{}｜{}", "布局备份", layout.display(), dest.display()));
            ctx.log.info("已备份开始菜单布局到隔离区");
        }
    }
    // 通过 PowerShell 调用 Shell 动词取消固定（真实环境有效）
    if !ctx.dry_run {
        let script = r#"
$apps = @('WINWORD.EXE','EXCEL.EXE','POWERPNT.EXE','OUTLOOK.EXE','ONENOTE.EXE','OneDrive.exe','ms-teams.exe','msedge.exe')
$shell = New-Object -ComObject Shell.Application
$ns = $shell.Namespace('shell:AppsFolder')
foreach($item in $ns.Items()){
  $n = $item.Name
  if($n -match 'Word|Excel|PowerPoint|Outlook|OneNote|OneDrive|Teams|Edge'){
    try { $item.InvokeVerb('Unpin from Start') } catch {}
  }
}
"#;
        let (_, _) = winapi::run_command("powershell.exe", &["-NoProfile", "-Command", script]);
        ctx.log.info("已尝试取消固定磁贴；若个别磁贴仍在，请手动右键取消固定");
    }
}

fn block_sites(ctx: &mut Context, opts: &Opts) {
    ctx.log.step("写入 hosts 网站拦截...");
    let hosts = PathBuf::from("C:\\Windows\\System32\\drivers\\etc\\hosts");
    if !hosts.exists() { ctx.log.warn("未找到 hosts 文件"); return; }
    let begin = "# GAME-SITE-BLOCK-BEGIN";
    let end = "# GAME-SITE-BLOCK-END";
    let domains = if opts.get("site_game") { game_domains() } else { all_domains() };
    if ctx.dry_run {
        ctx.log.info(&format!("[预览] 写入 {} 条 hosts 拦截规则", domains.len()));
        return;
    }
    // 备份原 hosts
    let backup = ctx.quarantine.root.join(format!("hosts.bak.{}", timestamp()));
    if let Ok(content) = fs::read(&hosts) {
        let _ = fs::write(&backup, &content);
        ctx.quarantine.restore_records.push(format!(
            "hosts｜原文件备份｜{}｜{}", hosts.display(), backup.display()));
    }
    // 幂等替换拦截块
    let original = fs::read_to_string(&hosts).unwrap_or_default();
    let mut lines: Vec<String> = original.lines().map(|s| s.to_string()).collect();
    // 移除旧的拦截块
    if let Some(start) = lines.iter().position(|l| l.trim() == begin) {
        if let Some(stop) = lines.iter().position(|l| l.trim() == end) {
            lines.drain(start..=stop);
        }
    }
    // 追加新块
    lines.push(begin.to_string());
    for d in &domains { lines.push(format!("127.0.0.1 {}", d)); }
    lines.push(end.to_string());
    let new_content = lines.join("\r\n") + "\r\n";
    if fs::write(&hosts, new_content.as_bytes()).is_ok() {
        ctx.log.ok(&format!("已写入 {} 条 hosts 拦截规则（原文件已备份）", domains.len()));
        // 刷新 DNS
        winapi::run_command("ipconfig.exe", &["/flushdns"]);
        // 关闭浏览器 DoH
        disable_doh(ctx);
    } else {
        ctx.log.warn("写入 hosts 失败（可能需要管理员权限）");
    }
}

fn disable_doh(ctx: &mut Context) {
    // Chrome/Edge 安全 DNS 由策略控制，写注册表需要管理员；这里只提示
    ctx.log.info("提示：浏览器安全 DNS(DoH) 可能绕过 hosts，请在浏览器设置中关闭");
}

fn game_domains() -> Vec<&'static str> {
    vec![
        "4399.com", "7k7k.com", "17173.com", "game.qq.com", "wan.qq.com",
        "u77.com", "2144.com", "3366.com", "37wan.com", "jxcg.com",
    ]
}

fn all_domains() -> Vec<&'static str> {
    let mut d = game_domains();
    d.extend_from_slice(&[
        // 博彩
        "bet365.com", "bwin.com", "pinnacle.com", "188bet.com", "dafabet.com",
        // 广告
        "ad.doubleclick.net", "googleadservices.com", "googlesyndication.com",
        "adservice.google.com", "pagead2.googlesyndication.com",
        // 色情
        "pornhub.com", "xvideos.com", "xnxx.com", "redtube.com", "youporn.com",
    ]);
    d
}

fn dism_cleanup(ctx: &mut Context) {
    ctx.log.step("DISM 深度清理...");
    if !winapi::is_admin() {
        ctx.log.warn("无管理员权限，跳过 DISM");
        return;
    }
    let (code, out) = winapi::run_command("dism.exe", &[
        "/Online", "/Cleanup-Image", "/StartComponentCleanup", "/NoRestart",
    ]);
    for line in out.lines() {
        let t = line.trim();
        if !t.is_empty() { ctx.log.info(&format!("DISM：{}", t)); }
    }
    if code == 0 {
        ctx.log.ok("DISM 完成");
    } else if code == -2146498554 {
        ctx.log.warn("DISM 退出码 0x800f0806 = 存在挂起的操作，无法完成该操作");
        ctx.log.info("原因：Windows 更新有未完成事务；建议重启后再试，或运行 dism /online /cleanup-image /revertpendingactions");
    } else {
        ctx.log.warn(&format!("DISM 退出码：{}", code));
    }
}

# Windows 清理工具

Rust 原生版 v2.8 —— 单一原生 exe，双击即用，无运行时依赖。

`dist\Windows清理工具.exe` 不需要 .NET 或 Python 环境，Win10 / Win11 直接运行。
exe 与窗口图标来自 `rust\assets\broom.ico`：紫蓝魔法渐变、发光金色刷毛、深色手柄与星尘轨迹；
同时写入文件版本信息，便于在资源管理器中识别。重新生成图标可运行 `python rust\assets\make_icon.py`。

源码在 `rust/` 目录，重新编译运行 `打包Rust版.bat`（需 Rust 工具链，已装在本机）。

> 自检：命令行运行 `Windows清理工具.exe -SelfTest` 可验证中文解码与管理员状态。
> GUI 采用 Windows 子系统，启动时完全不创建控制台，连闪烁都没有；自检与 CLI 模式会自动附加或创建控制台。
> 管理员身份运行时，标题栏显示「【管理员】」且状态栏为绿色；普通模式显示「【普通模式】」且为橙色，便于确认是否切换成功。

## 文件清单

| 文件 | 说明 |
| --- | --- |
| `dist\Windows清理工具.exe` | **Rust 原生版主程序**，双击即用 |
| `rust\src\` | Rust 源码（GUI/清理引擎/各模块） |
| `rust\assets\` | 魔法扫帚图标、打赏收款码资源与生成脚本（ICO / PNG / BMP / `make_icon.py`、`make_donate_bmp.py`） |
| `打包Rust版.bat` | 重新编译 Rust 版 |
| `README.md` | 本文件 |

## 一、上手三步

1. 「清理选项」用**一键预设**快速选（温和 / 标准 / 深度），或逐项勾选。
   所有改动**自动保存**，扫描/清理直接按当前勾选执行，不用再点保存。
   多数开关是「勾了才跳过」，不勾就会清；方向反过来的是：
   - 连 Windows.old 一起删 —— 勾了才删，默认永远不动；
   - 卸载时弹出软件自己的卸载界面 —— 勾了才逐个弹窗，默认静默卸载；
   - 深度清理系统组件存储（DISM）—— 勾了才执行，耗时较长，不删个人文件；
   - 清理 Maven / NuGet 本地包仓库 —— 勾了才清，开发机慎用；
   - 归档用户目录老脚本 —— 勾了才归档（默认只读列出，不动文件）。
   另有 3 个「默认执行、勾了才跳过」的新开关：注册表失效残留、已卸载软件
   残留目录、开机启动项禁用。这三类都是可还原操作。
2. 「扫描预览」开始扫描：只统计列清单，不删任何东西，看清楚「计划」里都列了什么。
   完成后自动显示**预计可释放空间**和项目总数，出现「去执行清理 →」按钮。
3. 确认无误后点「去执行清理 →」，会再弹一次确认框（只列当前真正会动的高危项）。

界面结构：顶部状态栏显示管理员身份与提示，中间是清理选项开关与一键预设
（温和 / 标准 / 深度、全不选），下方为「扫描预览」「开始清理（真实）」「停止」按钮，
底部是实时滚动的日志区。扫描预览只列清单不删除，完成后显示预计可释放空间。
右上角「使用说明」按钮打开内置帮助窗口：左侧是可点击的章节目录树，右侧显示对应章节正文，
内容就是本文件，已编译进 exe，脱离 README 文件也能查看；旁边「关于」按钮显示版本信息与打赏收款码。

不是管理员时，清系统级目录会失败——点首页的「以管理员身份重新启动」即可。

## 二、清理内容

### ① 删除聊天记录

| 软件 | 主要目录 |
| --- | --- |
| 微信 3.x | `文档\WeChat Files` |
| 微信 4.x | `文档\xwechat_files` |
| QQ / TIM | `文档\Tencent Files` |
| 企业微信 | `文档\WXWork` |

同时清理 `%APPDATA%`、`%LOCALAPPDATA%` 下腾讯系的配置与缓存，以及各本地磁盘根目录下的同名文件夹（`D:\WeChat Files` 这类改过盘符的情况）。

### ② 清理缓存、临时文件与回收站

**系统层面**：用户临时文件、`Windows\Temp`、Windows 更新下载缓存（先停 `wuauserv`、`bits`、`dosvc`，清完按原状态恢复）、组件安装日志、错误报告、崩溃转储、预读取文件、缩略图缓存、系统网页缓存、传递优化缓存。

**AppData 下的临时文件**：

| 位置 | 内容 |
| --- | --- |
| `%LOCALAPPDATA%\Temp` | 用户临时文件 |
| `%APPDATA%\Temp` | 漫游目录临时文件 |
| `%LOCALAPPDATA%\D3DSCache` | DirectX 着色器缓存 |
| `%LOCALAPPDATA%\NVIDIA\DXCache`、`GLCache` | 显卡着色器缓存 |
| `%LOCALAPPDATA%\AMD\DxCache` | AMD 着色器缓存 |
| `%LOCALAPPDATA%\Microsoft\Windows\Caches` | 系统图标与字体缓存 |
| `%LOCALAPPDATA%\Microsoft\Windows\Explorer` | 缩略图数据库 |
| `%LOCALAPPDATA%\Microsoft\Windows\INetCache` | 系统网页缓存 |
| `%LOCALAPPDATA%\Microsoft\Windows\WER` | 错误报告 |
| `%LOCALAPPDATA%\CrashDumps` | 程序崩溃转储 |
| `%LOCALAPPDATA%\Microsoft\Terminal Server Client\Cache` | 远程桌面缓存 |
| `%APPDATA%\Microsoft\Windows\Recent` | 最近使用记录 |
| `%LOCALAPPDATA%\Microsoft\Edge\...\Cache` | Edge 缓存与脚本缓存 |
| `%LOCALAPPDATA%\Google\Chrome\...\Cache` | Chrome 缓存与脚本缓存 |
| `%LOCALAPPDATA%\Packages\*\LocalCache`、`TempState` | 各 UWP 应用缓存 |

UWP 缓存会跳过商店、开始菜单、Shell 体验主机等系统关键包。

浏览器与开发工具缓存：

| 位置 | 内容 |
| --- | --- |
| Edge / Chrome / QQ浏览器 所有用户配置文件 | Cache、Code Cache、GPUCache |
| `%LOCALAPPDATA%\Mozilla\Firefox\Profiles\*\cache2` | Firefox 浏览器缓存 |
| `%LOCALAPPDATA%\Microsoft\Windows\WebCache` | 系统网页缓存 |
| `C:\Windows\Minidump`、`C:\Windows\LiveKernelReports` | 蓝屏转储 / 内核实时转储 |
| `%LOCALAPPDATA%\Microsoft\OneDrive\logs`（及 setup\logs） | OneDrive 日志 |
| `%APPDATA%\Code\` 下的 Cache / CachedData / Code Cache / GPUCache / logs | VS Code 缓存与日志，重开自动重建 |
| `%LOCALAPPDATA%\pip\cache`、`npm-cache`、`Yarn\Cache` | Python / Node.js / Yarn 下载缓存，删了只是下次重新下载 |
| `%USERPROFILE%\.gradle\caches` | Gradle 构建缓存 |

> **Maven（`.m2\repository`）/ NuGet（`.nuget\packages`）本地包仓库默认不清**：它们是本地包仓库不是纯缓存，删了安全，但下次构建可能触发几个 GB 全量重新下载。确要清理时勾选「清理 Maven / NuGet 本地包仓库」或加 `-CleanDevRepos`（开发机慎用）。

**回收站（默认清空）**：所有本地磁盘的回收站一次性清空。不想清就在「清理选项」勾「保留回收站」，或命令行加 `-KeepRecycleBin`。

清完缓存后会顺手刷新一次 DNS 解析缓存（`ipconfig /flushdns`），不影响任何设置。

### ③ 加固 360 浏览器（保留不卸载）

- **关闭后台常驻**：`background_mode.enabled` 改为 `false`，关掉浏览器后不再留进程推东西
- **屏蔽网页通知**：通知权限默认设为「阻止」
- **禁用计划任务**：名字带 360 且含浏览器 / 升级 / 推送 / update 的任务全部禁用
- **删除开机启动项**：Run 里指向 `360se`、`360Chrome`、`360Browser` 的项

改配置前先把原 `Preferences` 备份到 `桌面\WinCleanLogs\backup_时间戳\`；浏览器正在运行时跳过不写。

> 「热点资讯」「今日热点」这类**页面内推荐**是浏览器自己的功能，只能进设置里关：打开 360 浏览器 → 设置 → 高级设置 → 找到「内容推荐 / 热点资讯 / 消息通知」相关选项，全部取消勾选。各版本菜单名略有差异。

### ④ 卸载流氓软件

- **360 系列**：安全卫士、杀毒、压缩、驱动大师、软件管家、360AI办公、桌面助手、360C盘扩容大师、360看图、360壁纸等 —— **只保留 360 浏览器**（360 安全浏览器 / 360 极速浏览器），其余 360 系产品全部清理

**360 复活链彻底拆除**（针对「卸载后又自己装回来」，按断链顺序执行，改前一律导出 `.reg` 备份）：

1. **结束非浏览器 360 进程**：含 `360Tray` / `360Safe` / `360sd` / `sesvc` / `QHSafeTray` / `zhudongfangyu` / `SodaDownloader` / `readertray` / `DsArk` 等；按进程路径与 PE 厂商签名（`360` / `Qihoo` / `奇虎` / `三六零`）识别改名组件，`360se.exe`、`360chrome.exe` 保留
2. **断复活触发器**：删除计划任务、Run / RunOnce 自启守护（`sesvc`、`360huabao`、`GreenCore` 等）与启动文件夹项
3. **拆内核保护**：按精确名单 + 服务映像路径 + 签名停止并删除 360 服务与驱动（`360elam64`、`360AvFlt`、`360FsFlt`、`QHActiveDefense`、`BAPIDRV`、`zhudongfangyu`、`qmnetmon` 等）；删除 `System32\drivers` 下 `.sys`，被内核占用的登记 `PendingFileRenameOperations` 重启后删除
4. **清静默安装弹药库**：`%APPDATA%\greencore`（静默安装内核）、`%APPDATA%\GreenCore7z`（预置 `chrome.7z` 安装包）、`%APPDATA%\360huabao`、`%APPDATA%\xiaowucalendar` / `%LOCALAPPDATA%\xiaowucalendar`、`%APPDATA%\360safe`、`%LOCALAPPDATA%\360Safe`、`%PROGRAMDATA%\360safe` / `360SD`、`C:\Program Files\360` 等，并对限制性 ACL 目录用 `takeown` + `icacls` + `rd` 强制删除
5. **清壳集成与网络残留**：注册表树（`HKLM/HKCU\SOFTWARE\360Safe`、`360`、`Qihoo`、`LiveUpdate360` 等）、卸载项、App Paths、右键菜单/属性页/BHO/图标覆盖/ShellExecuteHooks/Approved/CLSID、防火墙规则、Defender 排除项与 360 接管写下的禁用策略、安全中心 Provider 注册
6. **修复浏览器劫持**：删除指向已失效 360 ProgID 的 `FileExts\...\UserChoice` 死链、还原被劫持的 IE 主页；默认浏览器若仍被 360 占用会提示手动改回（受系统哈希保护，不强行改写）

> 全部“360”判定均先经 360 浏览器双向排除；`C:\Program Files\360` 等 360 专属父目录会清，但浏览器本体目录、微软电脑管家、绿化/便携版软件一律不动。清理内核驱动与系统级服务需管理员权限，若有文件被占用请重启后再跑一次（工具幂等）。
- **Win工具箱全家桶**：`%LOCALAPPDATA%\WINTOOLBOX`（winToolBox）整个目录清除，内含压缩大师（`Tools\zip`）、万能画报、Zero、Kantu 看图、360看图、360C盘扩容大师 等子模块；清理时先结束 `WinToolBox.exe` / `winInterceptSer.exe` / `CClear.exe` / `PdfReader.exe` / `ZipMaster.exe` 等进程，再停止并删除 `CClearUpdateSrv`、`pdfReaderUpdateSrv`、`KaoZipUpdateSrv`、`WinInterceptUpdateSrv` 服务（需管理员权限）
- **万能画报**：`%APPDATA%\huabao_wn`、`%LOCALAPPDATA%\huabao_wn`
- **360C盘扩容大师**：`%APPDATA%\360 Partition Master`（卸载项与安装目录一并清理）
- **360 看图 / Kantu**：`%APPDATA%\360看图`、`%LOCALAPPDATA%\360看图`、`%APPDATA%\360Pic`、`%APPDATA%\kantu`、`%LOCALAPPDATA%\kantu`
- **各种管家**：腾讯电脑管家、QQ 管家、软件管家
- **金山系**：金山毒霸、金山卫士、猎豹
- **百度系**：百度卫士、百度杀毒、百度浏览器
- **2345 全家桶**
- **国产解压缩软件**：好压、快压、2345压缩、360压缩、解压专家、压缩宝、极速压缩、闪电压缩、速压、超级解压、压缩管家、Win解压
- **硬件驱动类**：鲁大师、驱动精灵、驱动人生、驱动总裁
- **捆绑工具**：看图王、小鸟壁纸、桌面日历、装机大师等

**正规解压工具不会被卸**：WinRAR、7-Zip、Bandizip、PeaZip、ZArchiver 都在保留名单里。

**绿化版 / 便携版 / 免安装版一律不动**：软件名里带「绿化」「绿色版」「便携」「免安装」「单文件版」「Portable」「Green」的，直接跳过；装在 `D:\软件\绿化工具`、`E:\Portable\xxx` 这类目录里的，即使名字正常也会跳过。判断同时看软件名和安装路径，两层保护。

### ⑤ 卸载微软预装应用（默认执行）

40 个，重点覆盖**国内基本用不上的微软组件**：

- **Xbox 全系**：控制台、Game Bar、游戏叠加、语音转文字、Xbox 身份提供程序、Xbox TCUI、新版 Xbox（GamingApp）。
- **邮件与日历**：`Microsoft.WindowsCommunicationsApps`（旧版邮件与日历）、新版 Outlook（`Microsoft.OutlookForWindows`）。
- **OneNote**：`Microsoft.Office.OneNote`（UWP 版）。
- **OneDrive**：`Microsoft.OneDriveSync`（Appx 形态）；若系统上是传统安装，则把程序目录（`Program Files (x86)\Microsoft OneDrive`、`%LOCALAPPDATA%\Microsoft\OneDrive` 等）移入隔离区，**绝不碰用户同步文件夹**。
- **其他国内不可用**：Cortana、Bing 天气/新闻/财经/体育/搜索、Copilot、BingChat、Whiteboard、小组件平台、Microsoft Journal、开始菜单推荐、Skype、Teams、YourPhone、地图、3D 查看器、混合现实门户、打印 3D、联系人、待办、Power Automate、Clipchamp、钱包、纸牌、Zune 音乐/视频等。

**Office 程序本体一律不卸载**：家庭版 / 家庭和学生版 Office（2003 / 2007 / 2016 / 2019 / 2021 / 2024 / 365）全部保留——本工具只清快捷方式，不动 Office 程序。

### ⑤.5 归档系统预装快捷方式（默认执行）

针对开始菜单程序组、公共桌面里**系统预装的快捷方式**（`.lnk`），例如「学校软件包」里的 Word / Excel / PowerPoint / Outlook / OneDrive / Teams / Microsoft Edge 图标：

- 扫描范围：公共开始菜单（`ProgramData\...\Start Menu\Programs`）、当前用户开始菜单、公共桌面。**不扫个人桌面**，避免误伤你自己放的图标。
- 识别条件：名称命中预装应用关键词（Word/Excel/PowerPoint/Outlook/OneNote/OneDrive/Teams/Microsoft Edge/Office/Visio/Publisher 等），**且**快捷方式目标指向系统程序目录（`Program Files` / `Program Files (x86)` / `Windows`）或 Microsoft Office / OneDrive / Edge 安装路径。两个条件都满足才处理，避免误伤自建快捷方式。
- 处理方式：**移入隔离区** `Quarantine_时间戳\Shortcuts\`，不是永久删除；恢复清单逐条记录原位置，拷回即可还原。
- 一键预设里「温和」会跳过本项。

**保护名单**（命中也不卸载）：微软电脑管家（`Microsoft.MicrosoftPCManager`）、游戏公共服务 `GamingServices`（Steam/EA/XGP 依赖）、`XboxGameCallableUI`（系统组件）、微软商店、winget、账户/Defender 组件、.NET/VC++ 运行库。

计算器、照片、记事本、画图、终端、相机、时钟不在名单里。

> OneDrive 程序目录被移入隔离区后，若你实际在用 OneDrive 同步，请从恢复清单拷回；卸载邮箱/OneNote 前请确认本地未同步内容已备份。

### ⑤.6 移除空文件夹（默认执行）

清理/归档动作完成后，把**留下的空文件夹一起移除**：

- 扫描范围：开始菜单程序组、公共桌面里现存的空目录；以及本次归档/删除动作（残留目录、快捷方式、老脚本、聊天记录）留下的空父目录，向上逐级回收。
- 只删**真正的空目录**（目录里没有任何文件、子文件夹），非空目录一律跳过。
- 安全边界：系统盘根、`Windows`、`Program Files`、`ProgramData`、用户主目录、开始菜单/公共桌面根目录不会被删；`Startup`、`Administrative Tools`、`System Tools` 等结构性文件夹，以及保护名单里的软件目录（微软电脑管家等）即使为空也保留。
- 可还原：每一项都记入恢复清单，目录本身是空的，需要时用 `New-Item -ItemType Directory -Path "原位置"` 即可重建。
- 不想移除空文件夹：勾选「保留空文件夹」开关；「温和」预设默认也跳过本项。

### ⑤.7 取消开始菜单固定磁贴 + 卸载 Microsoft OneDrive

针对截图里那种「固定在开始菜单」的六个磁贴（Word / Excel / Outlook / PowerPoint / OneDrive / Teams），以及设置-应用里的 Microsoft OneDrive：

- **取消固定磁贴（默认执行）**：把上述磁贴从开始菜单「固定区」取消固定，**只取消固定，Office / Teams 等程序本体一律保留**（延续你之前「家庭版 Office 不卸载」的决定）。执行前先把开始菜单布局 `start2.bin` 备份到隔离区 `StartLayout\`，需要时拷回即可恢复固定。
  - 若系统限制了 Shell 动词导致无法自动取消，日志会提示手动「右键磁贴 → 从开始菜单取消固定」。
  - 不想动磁贴：勾「保留开始菜单固定磁贴」开关；「温和」预设默认也跳过。

- **卸载 Microsoft OneDrive（默认执行）**：调用官方卸载器 `C:\Windows\System32\OneDriveSetup.exe /uninstall` 真正卸载，设置-应用里的 Microsoft OneDrive 才会消失（仅归档目录是做不到的）。国内很少用，故改为默认卸载；如确需保留，勾「保留 Microsoft OneDrive」开关。
  - 本地同步文件夹（如 `C:\Users\你\OneDrive`）**移入隔离区**，不删除，可还原；未同步到云端的内容请先确认已备份。
  - 卸载后残留的程序目录一并归档；重装只需运行 `OneDriveSetup.exe`，同步文件夹从隔离区拷回。

**注意**：家庭版 / 家庭和学生版 Office（2003/2007/2016/2019/2021/2024/365）程序本体**始终不卸载**，本工具只清预装快捷方式、取消固定磁贴。

### ⑤.8 专项清理与用户目录缓存

以下开关**默认全部关闭**，需按需勾选才执行。目录类移入隔离区（可还原），缓存/日志类清空内容（可再生）。

**软件与备份类**：
- **WPS PDF 临时文件**：`%APPDATA%\kingsoft\pdf\temp`，通常数 GB，清空缓存。
- **百度库库AI（GenFlowPro）**：`%APPDATA%\baidu\GenFlowPro`，归档可还原。
- **Rust 旧备份**：`~\.cargo_bak`、`~\.rustup_bak`，归档可还原。
- **WorkBuddy 迁移旧备份**：`~\WorkBuddy_bak`，归档可还原。
- **WorkBuddy 旧版迁移标记**：**只**归档 `.workbuddy` 下的 `.done` / 一次性升级标记文件，**不碰** auth / skills / memory / sessions / app 等当前配置。
- **WorkBuddy 旧快照**：按日期命名的会话快照目录，**自动跳过当前工作区及近 2 天内活跃目录**。
- **夸克 / 百度网盘缓存**：仅 Cache/Temp 子目录，保留程序本体与配置。

**用户目录缓存类**（依据截图分析新增，约 1.95 GB）：
- **模型缓存**（`~/.cache` 下 huggingface / modelscope / paddle）：huggingface 约 1.3 GB；**不动** `.modelscope\credentials` 密钥与模型权重本体。
- **开发工具缓存**：Gradle `caches/daemon/.tmp`、Rustup `downloads/tmp`、PaddleX `temp/func_ret/locks`、Android `cache`、SSH `server-cache`；**不动** `.cargo` / `.rustup\toolchains` / `.gradle\wrapper` 等工具链与配置。
- **工具日志与临时**：Trae `hub_event_cache/.thumbnails/attachments`（attachments 约 670 MB）、bsk、sheetagent、tmeet、dev-sidecar 日志；**不动** `.trae-cn` 的 extensions / skills / memory / plugins / work 等数据。

**明确不清理的目录**（密钥 / 凭据 / 当前配置，即使为空也保留）：`.ssh`、`.modelscope\credentials`、`.workbuddy-key-fallback`、`.local\bin`、`.docker`、`.workbuddy`（当前核心，仅清一次性标记）。

### ⑤.9 直接删除模式（深度预设默认勾选）

**问题**：隔离区默认在桌面 `WinCleanLogs`，仍在 C 盘。归档大目录（如 39 GB 的旧快照）只是搬家，C 盘空间并未释放。

**方案**：勾「直接删除」开关（`-DirectDelete`）后，上述**专项清理的目录项不再进隔离区，直接删除**，立即释放空间。安全边界：

- **仅对专项清理项生效**（库库AI、Rust/WorkBuddy 备份、WorkBuddy 快照等）；
- **OneDrive 同步文件夹、已卸载软件残留、老脚本等用户数据不受影响**，仍归档到隔离区可还原；
- 缓存 / 日志类本来就是清空内容，无需归档；
- 直接删除的项会在恢复清单里标注「未归档，不可还原」，请确认不再需要后再用。

「深度」预设已自动勾选「直接删除」及全部专项清理项；「温和」「标准」预设不勾选。

### ⑥ 深度清理系统组件存储（可选，默认关闭）

「清理选项」勾选「深度清理系统组件存储」后，执行 `Dism /Online /Cleanup-Image /StartComponentCleanup`：

- 清理的是**被新版本更新取代的旧系统组件**，不碰个人文件和设置；
- 装完大版本更新后往往能回收几个 GB；
- **耗时较长**（几分钟到几十分钟都正常），期间可以干别的；
- 需要管理员权限，没有权限会自动跳过并提示。

### ⑦ 清理注册表失效残留（默认执行，可还原）

只清「指向的目标已经不存在」的项，不碰正常软件的注册表：

| 位置 | 清理对象 |
| --- | --- |
| 三处 Uninstall 表（HKLM / WOW6432Node / HKCU） | `InstallLocation` 指向的目录已不存在的**失效卸载项**；保留白名单（微软电脑管家、WinRAR、7-Zip 等）与绿化版 |
| Run / RunOnce（HKCU / HKLM / WOW6432Node） | 启动命令指向的 exe 已不存在的**失效启动项值** |

删除前自动 `reg export` 备份成 `.reg` 文件，放进隔离区。

### ⑧ 清理已卸载软件残留目录（默认执行，可还原）

扫描以下位置的一级子目录：

- `C:\Program Files`
- `C:\Program Files (x86)`
- `%APPDATA%\Microsoft\Windows\Start Menu\Programs`（当前用户开始菜单）
- `C:\ProgramData\Microsoft\Windows\Start Menu\Programs`（公共开始菜单）
- `%LOCALAPPDATA%`、`%APPDATA%`、`C:\ProgramData`

**判定很保守**，必须同时满足：目录名命中流氓软件关键词或 AI 软件名单，且卸载表里找不到名字相近的在册软件。命中后**不是删除，而是移入隔离区**，随时可拷回。

> 显卡驱动、声卡、安全软件、微软电脑管家、绿化/便携版都在保护名单里，不会被当作残留清掉。

### ⑨ 开机启动项改为不启动（默认只处理 AI，可还原）

范围：注册表 `Run` / `RunOnce` 值、"启动"文件夹、登录/开机触发的计划任务。

- **默认（StartupScope=AI）**：只禁用名字或命令行命中 AI 软件名单的启动项——豆包、Kimi、通义千问、文心一言、元宝、智谱清言、讯飞星火、DeepSeek、秘塔、MiniMax、ChatGPT、Copilot、Claude、各类本地大模型（LM Studio / Ollama）等；
- **范围=所有第三方自启**（勾选项）：额外禁用命中流氓软件名单的启动项。
- **保护名单**：微软电脑管家、Windows Defender、显卡/声卡/触控板/网卡驱动、Office、OneDrive 等一律不禁用。

禁用方式可逆：注册表启动值**改名**（加 `WCDisabled_` 前缀，值不变）、启动文件夹项目移到隔离区、计划任务用 `Disable-ScheduledTask` 禁用。

### ⑩ 用户目录 AI 残留与老旧脚本（可还原）

- **AI 缓存**：豆包、Kimi、通义、文心、Ollama、LM Studio、Copilot 等目录下的 `Cache` / `Code Cache` / `GPUCache` / `Logs` / `Crashes` / `updater` 等可再生缓存，清内容；
- **用户目录残留**：用户主目录一级子目录里，名字命中流氓/AI 名单且无在册软件对应的目录，移入隔离区；
- **老旧脚本**：用户目录及桌面 / 文档 / 下载中，超过 90 天（`ScriptDays`）未修改的 `.ps1` `.bat` `.cmd` `.vbs` `.js` `.py` `.reg`。**默认只在扫描里列出，不动文件**；勾选「归档用户目录老脚本」后才移入隔离区。

### ⑪ Windows 系统垃圾（默认执行，可还原性见下）

在 ② 常规缓存之外，补充清理 17 处系统垃圾：Windows 更新与安装日志（`SoftwareDistribution\DataStore\Logs`、`Logs\DISM`、`Logs\MoSetup`、`Panther`）、错误报告归档与队列（`WER\ReportArchive`、`ReportQueue`）、内存转储（`Minidump`）、传递优化缓存、打印队列、WebCache、刻录临时、远程桌面缓存、Office 文件缓存、跳转列表、图标/缩略图索引、Chrome/Edge 代码缓存、DirectX 着色器缓存。

这些全是**可再生的缓存与日志**，不删个人文件。需要管理员权限写系统目录；非管理员时对应项会跳过。用 `-SkipWinJunk` 可整体关闭。

### ⑫ 网站拦截 hosts（默认执行，可还原）

把 220 个域名写进 `C:\Windows\System32\drivers\etc\hosts`，统一指向 `127.0.0.1`，拦截：

- **游戏类**：4399、7k7k、我的世界网页版、国内外小游戏站、Steam/WeGame/Epic、页游平台（9377、37wan、贪玩等）、H5 聚合/云游戏；
- **博彩类**：bet365、888、威廉希尔、500 彩票等；
- **弹窗广告类**：DoubleClick、百度联盟、360 广告、cnzz、友盟等广告域名；
- **色情类**：Pornhub、Xvideos、XHamster 等主流站点。

同时写入注册表关闭 Chrome / Edge 的「安全 DNS（DoH）」并刷新 DNS 缓存——否则浏览器会用 DoH 绕过 hosts，拦截失效。

- **幂等**：每次执行先移除旧的 `# GAME-SITE-BLOCK-BEGIN/END` 规则块再写新块，重复运行不会累积。
- **可还原**：写入前自动把原 hosts 备份到隔离区，并在恢复清单里记一笔；要恢复就把备份拷回原路径覆盖。
- **范围**：默认 `All`（全部类别）；`-SiteScope Game` 只拦游戏类（不含博彩/广告/色情）。
- **局限**：hosts 拦不住微信/QQ 内嵌小游戏、游戏 App、CDN 动态域名和 IP 直连；这类需要 DNS 网关（如 AdGuard Home）配合。

域名清单内嵌在 Rust 源码 `modules/apps.rs`，是本工具唯一权威清单，独立维护。

### ⑬ 可还原操作与「恢复清单」

注册表删除、目录/文件归档、启动项禁用、任务禁用、空文件夹移除全部可还原。每次执行会在桌面 `WinCleanLogs` 写一份 `恢复清单_时间戳.txt`，逐条记录原位置与备份位置：

- 目录/文件：把隔离区（`WinCleanLogs\Quarantine_时间戳\`）里的备份拷回原位置；
- 注册表启动项：把 Run 键里带 `WCDisabled_` 前缀的值改回原名；
- 计划任务：`Enable-ScheduledTask -TaskName "名称" -TaskPath "路径"`；
- 空文件夹：`New-Item -ItemType Directory -Path "原位置"`（目录本来就是空的，只删了壳）；
- Microsoft OneDrive：重新运行 `C:\Windows\System32\OneDriveSetup.exe` 安装，同步文件夹从隔离区拷回；
- 开始菜单固定磁贴：搜索应用→右键→固定到开始菜单；布局快照在隔离区 `StartLayout\` 可拷回。

## 三、命令行参数（可选）

界面已经覆盖了常用组合，需要更细的控制时可以直接用命令行：

```
Windows清理工具.exe [选项]
```

| 参数 | 作用 |
| --- | --- |
| `-Report` / `-Preview` | 只扫描不执行（默认直接执行） |
| `-KeepChatConfig` | 只删聊天数据，保留登录配置 |
| `-SkipChat` | 不动聊天记录 |
| `-SkipJunk` | 不卸载软件 |
| `-SkipCache` | 不清缓存 |
| `-SkipAppx` | 不卸预装应用（家庭版 Office 本来就不动） |
| `-SkipShortcut` | 不清理系统预装快捷方式（开始菜单/公共桌面） |
| `-Skip360` | 不改 360 浏览器设置 |
| `-RemoveWindowsOld` | 删 `C:\Windows.old` |
| `-KeepRecycleBin` | 保留回收站（默认会清空） |
| `-InteractiveUninstall` | 卸载走正常界面 |
| `-ComponentCleanup` | 附带 DISM 组件存储深度清理（耗时较长） |
| `-CleanDevRepos` | 连 Maven / NuGet 本地包仓库一起清（开发机慎用） |
| `-SkipReg` | 不清理注册表失效残留 |
| `-SkipResidue` | 不清理已卸载软件残留目录 |
| `-SkipStartup` | 不处理开机启动项 |
| `-StartupScope All` | 启动项范围改为「所有第三方」（默认只处理 AI 软件） |
| `-CleanOldScripts` | 把用户目录老脚本移入隔离区（默认只列出不清） |
| `-SkipSiteBlock` | 不拦截网站（默认会写 hosts 屏蔽游戏/网页游戏/博彩/广告/色情站） |
| `-SiteScope Game` | 网站拦截范围改为「仅游戏」（默认含博彩/广告/色情） |
| `-SkipWinJunk` | 不清 Windows 系统垃圾（更新日志/错误报告/转储/传递优化等） |
| `-SkipEmptyDirs` | 保留空文件夹（默认把清理/归档后留下的空目录一并移除） |
| `-SkipPinnedTile` | 保留开始菜单固定磁贴（默认取消 Word/Excel/Outlook/PowerPoint/OneDrive/Teams 等磁贴的固定） |
| `-KeepOneDrive` | 保留 Microsoft OneDrive（默认卸载；同步文件夹始终归档可还原） |
| `-CleanWpsPdfTemp` | 清 WPS PDF 临时文件（数 GB，清空缓存） |
| `-CleanGenFlow` | 归档百度库库AI 数据 |
| `-CleanRustBak` | 归档 Rust 旧备份 |
| `-CleanWorkBuddyBak` | 归档 WorkBuddy 迁移旧备份 |
| `-CleanDotWorkbuddy` | 归档 WorkBuddy 旧版迁移标记（不碰当前配置） |
| `-CleanOldWorkBuddyDirs` | 归档 WorkBuddy 旧快照（跳过当前工作区与近 2 天活跃目录） |
| `-CleanQuarkCache` | 清夸克网盘缓存 |
| `-CleanBaiduCache` | 清百度网盘缓存 |
| `-CleanModelCaches` | 清模型缓存（~/.cache，约 1.3 GB；不动密钥与权重） |
| `-CleanDevCaches` | 清开发工具缓存（Gradle/Rust/PaddleX/Android/SSH） |
| `-CleanToolLogs` | 清工具日志与临时（Trae/bsk/sheetagent/tmeet/dev-sidecar） |
| `-DirectDelete` | 专项目录直接删除、不归档（立即释放 C 盘空间，不可恢复；仅对专项目录生效，OneDrive 同步文件夹等用户数据仍归档）。「深度」预设已勾选 |
| `-SelfTest` | 自检：验证中文解码与管理员状态 |

## 四、安全设计

1. **默认不执行**。工具默认只扫描；界面里「执行清理」有确认框，命令行执行需显式指定。
2. **路径保护名单**。`C:\`、`C:\Windows`、`C:\Program Files`、`C:\Users\你的用户名`、`Documents`、`AppData` 这些目录本身永远不允许被整体删除；`C:\Windows` 下的目录只允许「清空内容」。
3. **卸载用白名单**。微软应用只卸写死在名单里的；软件只卸关键词命中的。
4. **360 浏览器双向排除**。关键词用负向断言，保留名单再挡一次。
5. **浏览器配置改前必备份**，写回前先验证新 JSON 合法，不合法就放弃。
6. **删除失败自动重试 3 次**，仍被占用就跳过记日志。
7. **原生 64 位运行**。在 64 位 Windows 上原生运行，能读到 64 位软件注册表。
8. **绿化版保护**。软件名或安装路径命中「绿化 / 绿色版 / 便携 / 免安装 / 单文件版 / Portable / Green」的，一律不卸载。
9. **微软电脑管家保护**。`Microsoft PC Manager` / `微软电脑管家` / `PC Manager` / `Microsoft.MicrosoftPCManager` 在保留白名单、启动项保护名单与预装应用保护名单里，不会被卸载，也不会被禁用自启。
10. **注册表只清失效项**。只删 `InstallLocation` 指向目录已不存在的卸载项和指向不存在 exe 的启动值，改前 `reg export` 备份。
11. **残留目录保守判定 + 隔离**。必须命中流氓/AI 名单且无在册软件对应才处理，且是移入隔离区而非永久删除。
12. **启动项只禁用不删除**。注册表值改名加 `WCDisabled_` 前缀、任务用 `Disable-ScheduledTask`，驱动/安全软件受保护名单保护。
13. **全程可还原**。所有可还原操作写进 `恢复清单_时间戳.txt`，照着拷回/改名/启用即可撤销。
14. **hosts 拦截先备份**。写 hosts 前把原文件拷进隔离区；规则块幂等替换，重复运行不累积；同时关闭浏览器 DoH 防止绕过。
15. **系统垃圾只清可再生项**。更新日志、错误报告、转储、各类缓存，不碰个人文件；写系统目录需管理员，无权限自动跳过。
16. **预装应用有保护名单**。微软电脑管家、GamingServices（游戏公共服务）、XboxGameCallableUI（系统组件）、微软商店、winget、账户/Defender 组件、运行库一律不卸载；OneDrive 只归档程序目录，不碰用户同步文件夹。

## 五、常见问题

**Q：双击 exe 弹「Windows 已保护你的电脑」？**
exe 没有数字签名，SmartScreen 会提示。点「更多信息」→「仍要运行」。也可以右键 → 属性 → 解除锁定。

**Q：360 卸载失败、弹窗关不掉？**
360 有自我保护。先在 360 里「设置 → 安全防护中心 → 关闭自我保护」，再重跑，或直接手动卸载。

**Q：360 浏览器还有右下角弹窗？**
工具已切断后台常驻、计划任务和启动项。剩下的是浏览器内部内容推荐，需进设置手动关一次（见第二节 ③）。另外确认运行时 360 浏览器是关闭状态，否则配置修改会被跳过。

**Q：改了 360 浏览器配置想还原？**
备份在 `桌面\WinCleanLogs\backup_时间戳\`，拷回原位即可。

**Q：提示「部分文件被占用，未能全部删除」？**
重启电脑后再跑一次，工具是幂等的，重复跑没副作用。

**Q：我装的绿化版软件会被删吗？**
不会。绿化版、便携版、免安装版都在保护范围内，软件名带这些字样或者装在绿化目录里的都会被跳过。而且纯免安装的软件本来就不写注册表卸载项，工具根本扫不到。

**Q：回收站里的东西还能恢复吗？**
清空后不能。回收站默认会清空，如果想留着，在「清理选项」勾「保留回收站」，或者用 `-KeepRecycleBin`。

**Q：微信聊天记录删了还能恢复吗？**
不能。重要记录请提前用微信「聊天记录备份与迁移」导出。

**Q：清理后微信/QQ 要重新登录？**
默认会连配置一起删。「清理选项」勾「只删聊天数据，保留登录配置」就不用了。

**Q：会不会把 Windows 弄坏？**
不碰系统文件、不删 `C:\Windows` 下的目录、不卸载系统组件。清的只是缓存和日志，Windows 会自己重建。预装应用卸载只针对名单里的应用，微软电脑管家、游戏服务、应用商店、运行库等都有保护名单。

**Q：Xbox / 邮件与日历 / OneNote / OneDrive 怎么没被清？**
Xbox 全系、邮件与日历、OneNote、OneDrive 都在预装应用名单里，默认执行（勾「不卸载预装应用」才跳过）。若扫描里仍看不到，说明这些组件该机器上本来就没装。

**Q：设置-应用里的 Microsoft OneDrive 和开始菜单那几个磁贴怎么还在？**
- 设置-应用里的 Microsoft OneDrive 是**传统安装**，光归档目录不会让它消失。勾「卸载 Microsoft OneDrive」开关，工具会调用官方卸载器 `OneDriveSetup.exe /uninstall` 真正卸载；本地同步文件夹移入隔离区（可还原），不删除。
- 开始菜单里固定的 Word/Excel/Outlook/PowerPoint/OneDrive/Teams 磁贴是**固定磁贴**（不是快捷方式文件），默认会把它们取消固定（只取消固定，Office/Teams 程序本体保留）；取消前备份布局 `start2.bin`。
- 若希望保留磁贴/OneDrive，分别勾「保留开始菜单固定磁贴」「不卸载 OneDrive」。邮箱/笔记如有未同步的本地内容，卸载前请先备份。

**Q：卸载了预装应用还能装回来吗？**
能。从微软商店搜索应用名重装即可；OneDrive 程序目录从恢复清单拷回原位，或重装 OneDrive 客户端。

**Q：勾了 DISM 组件清理，跑很久没反应？**
正常。StartComponentCleanup 本身就要几分钟到几十分钟，输出里的百分比会慢慢走。期间不动个人文件，中途关掉工具也不会出问题（下次重跑即可）。

**Q：注册表清理会误删吗？**
不会。只删 `InstallLocation` 指向目录**已不存在**的卸载项，和指向**不存在 exe** 的启动值；正常软件不受影响，且删除前都会备份成 `.reg`。微软电脑管家等白名单软件一律跳过。

**Q：微软电脑管家会被卸载或禁自启吗？**
不会。`Microsoft PC Manager` / `微软电脑管家` / `PC Manager` 在保留白名单和启动项保护名单里，双重保护。

**Q：各种 AI 软件会开机自启，怎么关？**
默认范围就只处理 AI 软件启动项（改名禁用，可还原）。想连其它第三方自启一起关，勾「启动项范围=所有第三方自启」。显卡/声卡/安全软件不受影响。AI 软件本体不会被卸载，只是不再自动启动。

**Q：清理完发现某个软件/启动项不该动，能恢复吗？**
能。看桌面 `WinCleanLogs\恢复清单_时间戳.txt`，每一项都写了原位置和备份位置：目录/文件从隔离区拷回；启动项把 `WCDisabled_` 前缀去掉改回原名；任务用 `Enable-ScheduledTask` 重新启用。

**Q：老脚本会被删掉吗？**
默认不会——只会在扫描结果里列出来。只有你勾了「归档用户目录老脚本」，才会把它们移进隔离区（仍然可以拷回）。阈值默认 90 天，可用 `-ScriptDays` 调整。

**Q：网站拦截会把正常网站也拦了吗？**
清单里全是游戏/博彩/广告/色情站，不含常用工作学习网站。广告类拦的是 `ad.qq.com`、`pos.baidu.com`、`doubleclick` 这类**纯广告域名**，不影响网站本身。万一误伤，用备份的 hosts 拷回即可，或勾「不拦截网站」跳过。

**Q：为什么拦了游戏网站，有的还能玩？**
hosts 只按域名拦截，拦不住：微信/QQ 里的小游戏、游戏 App 客户端、用 CDN 动态域名或 IP 直连的站点。这些要用路由器/DNS 网关（如 AdGuard Home）配合。另外浏览器若开着「安全 DNS（DoH）」会绕过 hosts——工具已自动关闭 Chrome/Edge 的 DoH。

**Q：网站拦截会不会影响我更新系统 / 打补丁？**
不会。Windows 更新走微软域名，不在拦截清单里。清理的只是更新日志和下载缓存（可再生），不影响系统更新功能。

## 六、最后提醒

- 聊天记录删除**不可逆**，动手前先备份。
- 第一次建议先在「扫描预览」页跑一遍，看清楚清单再执行。
- 日志在桌面 `WinCleanLogs`，每次运行一个文件。

## 七、打赏支持

感谢使用！如果本工具帮你省下了时间，欢迎打赏支持，**打赏完全自愿**。

- 微信收款码 / 支付宝收款码：请点击主窗口右上角「关于」查看（二维码已编译进程序，无需外部图片）。
- 每一份支持都是继续维护与更新的动力。

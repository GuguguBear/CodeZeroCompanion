# CODE ZERO / FIELD COMPANION

面向《星际公民》CODE ZERO 救援网络的 Windows 现场终端。当前版本 **v0.5.7 / NEURAL FIELD**。

官网介绍：https://cz.cltbbs.com/companion

[![Windows](https://img.shields.io/badge/platform-Windows%2010%2F11-0078D4)](#系统要求)
[![Rust](https://img.shields.io/badge/built%20with-Rust%20%2B%20egui-orange)](#从源码构建)
[![License](https://img.shields.io/badge/license-MIT-white)](#许可证)

![NEURAL FIELD 主控台](screenshots/neural-main.png)

![NEURAL ACCESS 接入界面](screenshots/neural-auth.png)

## 这是什么

CodeZeroCompanion 是 CODE ZERO 网站的信标网络桌面客户端。

它把网页上的救援能力带进 Windows 桌面：

- 用令牌接入网站账号
- SSE 实时接收新信标、接单、完成和评价事件
- 只读读取 Star Citizen Game.log，识别本机玩家和倒地/重生/载具状态
- 全局快捷键确认倒地，并直接打开预填的紧急求援发布台
- 接受医疗信标、发布医疗求援、完成确认、双向评价、例外交接、关闭信标
- 本地事件日志、提示音、系统托盘、开机自启、窗口位置记忆
- NEURAL FIELD：程序化神经核心、94 节点动态网、丝带环、事件冲击波与全息 HUD
- 生命感核心：瞳孔跟随鼠标、自然眨眼、节点漂移、突触闪烁与点击脉冲
- 认证过场：TOKEN 校验、授权、拒绝共用同一套神经孔径动画；成功绽放、失败碎裂
- 三栏现场布局：操作员、现场状态、任务链、实时信号、网络动态、排行榜
- 值班切换：进入 / 结束值班，与网站 availability 同步
- 星际市场脉冲：最新玩家出售 / 求购挂单与价格
- 站内信计数与网络动态实时同步
- 终端式状态背光、链路诊断与底部审计命令行
- 开机自启使用当前用户注册表 Run 项，不需要管理员权限
- 最低窗口尺寸 1024 × 768，四边与四角支持拖拽缩放
- 删除令牌接入页冗余的网站按钮
- “执行接入”按钮整合到令牌输入行右侧，采用扁平终端样式
- 启动自动检测更新，下载校验后由临时更新器替换 exe 并重启
- 兼容新的行动网络字段：医疗、战争、佣兵、求援、组队

它是网页的补充，不是替代。网站仍然是账号、档案、信标网络和运营规则的主入口。

## 用它和不用它

| 场景 | 只用网站 | 配合现场终端 |
|---|---|---|
| 新信标提醒 | 需要切回浏览器并刷新 | SSE 实时通知，桌面提示 |
| 游戏内倒地 | 切出游戏、登录网页、手动填表 | 全局快捷键打开预填发布台，确认位置即可发送 |
| 接受信标 | 打开网页操作 | 桌面列表直接接受，打开完整现场简报 |
| 完成/评价 | 回到网页逐项操作 | 任务栏完成确认、双向评价、交接 |
| Game.log 状态 | 不读取 | 只读跟踪日志，识别玩家和本地状态 |
| 本地审计 | 无 | 完整操作日志，可复制 |
| 桌面常驻 | 浏览器标签页 | 托盘、开机自启、提示音、无边框窗口 |
| 使用成本 | 无 | 需要下载 exe、生成令牌 |

不用 CodeZeroCompanion 也可以完成网页上的核心救援流程。  
用它是为了减少切屏、重复输入和响应延迟。

## 它不做什么

- 不读取游戏进程内存
- 不注入游戏、不修改游戏文件
- 不自动发布信标，不自动接单，不自动开火
- 不保存网站密码或 RSI 登录凭据
- 不绕过网站权限、评价规则和调度规则
- 不代替网页的账号、档案和管理后台

## 安全模型

- 使用网站个人档案生成的令牌，不使用密码登录
- 令牌保存在本机 %APPDATA%\CodeZeroCompanion\config.json
- 服务端只保存令牌的 SHA-256 摘要
- 网络请求使用 HTTPS，禁止来源不匹配的写入
- 断线不再使用旧令牌，令牌失效会回到接入页
- Game.log 只读打开，不上传完整日志
- 没有遥测、广告或第三方统计
- 所有源码都在本仓库，可自行审计

安全问题请阅读 [SECURITY.md](SECURITY.md)。

## 截图

| NEURAL FIELD 主控台 | NEURAL ACCESS 接入 |
|---|---|
| ![NEURAL FIELD 主控台](screenshots/neural-main.png) | ![NEURAL ACCESS 接入](screenshots/neural-auth.png) |

## 系统要求

- Windows 10 / 11 x64
- 可选：Star Citizen LIVE 或 PTU 的 Game.log
- 不需要 Star Citizen 安装在默认路径；可以在界面中指定日志位置

## 下载

从 GitHub Releases 下载最新的 ZIP：

https://github.com/GuguguBear/CodeZeroCompanion/releases/latest

解压后运行 CodeZeroCompanion.exe。首次运行需要：

1. 登录 https://cz.cltbbs.com
2. 成员档案 → FIELD COMPANION / 桌面助手
3. 生成接入令牌
4. 把令牌粘贴到 NEURAL ACCESS 接入界面
5. 按回车接入

当前版本为 **v0.5.7**，发布包没有购买代码签名证书，Windows SmartScreen 可能提示未知发布者。这是发布环境限制，不是程序功能限制。

## 从源码构建

需要 Rust stable 工具链。在项目根目录执行：

    build.cmd

或：

    powershell -ExecutionPolicy Bypass -File .\build.ps1

脚本会构建 release，并把可执行文件复制到项目根目录：

    CodeZeroCompanion.exe

直接运行 cargo build --release 也可以，但 Cargo 默认只写入：

    target/release/code-zero-companion.exe

Cargo 没有内置的构建后复制步骤，所以直接 Cargo 构建时项目根目录的 exe 不会自动更新。

项目使用：

- Rust 2021
- eframe / egui 0.31
- ureq（HTTPS / JSON）
- 全局快捷键与系统托盘
- 不依赖 Node.js、WebView2 或本地 Web 服务

## 目录

    src/main.rs         主程序：认证、SSE、Game.log、信标操作、设置
    src/neural_ui.rs    NEURAL FIELD 背景、程序化核心、三栏 HUD 与接入界面
    assets/             品牌图标和窗口图标
    build.rs            Windows 版本资源
    Cargo.toml          依赖与构建配置
    screenshots/        界面截图
    SECURITY.md         安全模型与漏洞报告
    CONTRIBUTING.md     贡献说明
    LICENSE             MIT

## 参与贡献

欢迎提交可复现的问题、UI 细节改进、Game.log 解析样本和安全审计意见。

请先阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。

## 许可证

MIT License。详见 [LICENSE](LICENSE)。

本项目是非商业玩家组织概念项目。《星际公民 / Star Citizen》及相关名称与素材归 Cloud Imperium Games 所有。本项目与 CIG 无隶属关系。

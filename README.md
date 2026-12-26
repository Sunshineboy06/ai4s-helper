# 合肥工业大学AI4S使用助手（Windows / macOS）

让合肥工业大学师生在**非校园网环境**下，免客户端 VPN 审批、免手动 F12 抓包，在 Windows 和 macOS 电脑端轻松使用学校 AI4S 科研一体化平台大模型（每日 1 亿免费 Token）。

## 双端全功能特性

| 能力 | Windows 版 | macOS 版（Apple Silicon / Intel） |
| --- | --- | --- |
| 内置 WebVPN 登录与 HttpOnly Cookie 提取 | WebView2 原生支持 | WKWebView 原生支持 |
| 验证码 OCR + 启动自动登录 | 内置 12 MB 离线模型，无需联网识别 | 内置 12 MB 离线模型，无需联网识别 |
| 账号密码与 `sk-` 密钥本机加密 | Windows DPAPI | macOS 系统钥匙串（Keychain） |
| 后台运行与自动保活 | 右下角托盘常驻 + 3 分钟保活 | 顶部菜单栏 + 点击 Dock 唤起 + 3 分钟保活 |
| 核心形态 | 本地代理 + SSE 截断净化 + Learning OS 自动同步 | 本地代理 + SSE 截断净化 + Learning OS 自动同步 |
| 端口自愈与发现文件 | `%APPDATA%\cn.edu.hfut.ai4s-helper\runtime.json` | `~/Library/Application Support/cn.edu.hfut.ai4s-helper/runtime.json` |

> 验证码 OCR 使用内置离线模型（基于 MIT 许可的 [ddddocr](https://github.com/sml2h3/ddddocr) 裁剪，约 12 MB），识别完全在本机完成，不会上传验证码图片。模型与字符集位于 `src-tauri/models/captcha/`。

## 三步快速上手

1. **登录学校 WebVPN**：运行助手，启动时自动检查已有会话。**首次登录**只需在弹出的官方统一身份认证窗口输入学号、密码和图片验证码；勾选「记住学号与密码」并登录成功后，之后每次启动助手都会用内置 OCR 自动识别验证码并登录 WebVPN。若学校要求二次验证，助手会自动弹出官方窗口让你手动完成。
2. **填入并保存 AI4S 密钥（仅需一次）**：点击「打开平台取密钥」复制 `sk-...`，粘贴并点击「验证并保存」即可长期复用，并自动同步给 Learning OS。
3. **在客户端直接使用**：
   - **Learning OS（校友推荐）**：支持自动发现本助手并同步配置，也可在 `设置 › AI › 自己填 API Key` 填入 `http://127.0.0.1:8787/v1`。
   - **其他客户端（Claude Code / Codex / WorkBuddy / DeepSeek Harness / Cherry Studio / Chatbox）**：填入 `http://127.0.0.1:8787/v1`（Claude Code 使用 `http://127.0.0.1:8787`）与自己的 `sk-` 密钥即可。

## 自动更新

发现新版本后点击「下载新版」，助手会在后台下载安装包并显示进度。下载完成后按钮变为「安装并重启」，点击后会自动替换当前程序并重新启动助手（Windows 便携版直接替换 exe；macOS 替换 .app 应用包）。

> **macOS 首次打开提示**：由于开源个人分发未购买 Apple 商业开发者公证证书，macOS 首次打开若提示「无法验证开发者」或「已损坏」，在「应用程序」中拖入后于终端执行一次：
> ```bash
> xattr -cr "/Applications/合肥工业大学AI4S使用助手.app"
> ```
> 即可正常打开。

## Learning OS 自动发现与同步协议（Windows / macOS 通用）

### 1. 端口自愈与运行时发现文件

- 默认优先监听 `127.0.0.1:8787`；若启动时 `8787` 被占用，自动顺延尝试 `8787..=8792`。
- 绑定成功或改端口后，原子写入发现文件（正常退出时自动删除）：
  - **Windows**：`%APPDATA%\cn.edu.hfut.ai4s-helper\runtime.json`
  - **macOS**：`~/Library/Application Support/cn.edu.hfut.ai4s-helper/runtime.json`

```json
{
  "app": "hfut-ai4s-helper",
  "name": "合肥工业大学AI4S使用助手",
  "version": "1.2.7",
  "pid": 29176,
  "port": 8787,
  "base_url": "http://127.0.0.1:8787/v1",
  "health_url": "http://127.0.0.1:8787/health",
  "sync_url": "http://127.0.0.1:8787/local/sync",
  "updated_at": "2026-12-25T19:58:34+08:00"
}
```

### 2. 健康检查与同步接口

- `GET {health_url}`：返回助手版本、会话状态、端口与推荐模型。
- `GET {sync_url}`：返回已加密保存的 `api_key`、`base_url`、`default_model`、`models` 与 `ready` 状态（带可信 Origin 白名单校验）。

## 如何打包 macOS（`.dmg`）与 Windows（`.exe`）

### 方式 A：没 Mac 电脑也能免费云端打出 macOS `.dmg`（推荐）
项目已内置 GitHub Actions 工作流 [.github/workflows/build-release.yml](.github/workflows/build-release.yml)：
1. 把本文件夹推送到任意 GitHub 仓库（公开或私有均可）。
2. 在 GitHub 仓库页面点击 **Actions → Build Desktop Releases (Windows & macOS) → Run workflow**（或推送 `desktop-v*` / `v*` tag 自动发布 Release）。
3. 约 5 分钟后直接下载：
   - `合肥工业大学AI4S使用助手-macOS-AppleSilicon.dmg`（M1/M2/M3/M4 Mac）
   - `合肥工业大学AI4S使用助手-macOS-Intel.dmg`（Intel Mac）
   - `合肥工业大学AI4S使用助手-Windows-x64.exe`

### 方式 B：在 Mac 本机直接构建
```bash
chmod +x scripts/build-macos.sh
./scripts/build-macos.sh              # 构建当前芯片架构 DMG
./scripts/build-macos.sh --universal  # 构建 Apple Silicon + Intel 通用 DMG
```

### 方式 C：在 Windows 本机构建
```powershell
cd src-tauri
cargo build --release --features tauri/custom-protocol
```

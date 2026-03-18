# ClawInput

ClawInput 是一个运行在 Windows 上的桌面 AI 写作辅助工具，使用 `Tauri 2 + Rust + Vue 3 + TypeScript` 构建。  
它不是 IME，也没有接入 TSF，而是通过全局热键、选中文本抓取、剪贴板回退和粘贴注入来完成“抓取文本 -> AI 改写 -> 回填原应用”的工作流。

目前项目包含两种窗口模式：

- `Assistant Mode`：完整助手窗口，默认热键 `Alt + Space`
- `Suggestion Mode`：紧凑建议窗口，默认热键 `Alt + ]`

两种模式共用同一套模型配置、动作配置、历史记录、剪贴板恢复逻辑和回填逻辑。

## 当前技术栈

### 前端

- `Vue 3.5`
- `TypeScript`
- `Vite 8`
- `UnoCSS`
- `@tauri-apps/api`

### 后端 / 桌面层

- `Tauri 2`
- `Rust 2021`
- `reqwest`：请求 OpenAI 兼容接口
- `serde / serde_json`：配置和数据序列化
- `uuid`：模型配置 id
- `windows` crate：调用 Win32 API，处理热键、剪贴板、窗口和输入注入

### 当前 UI 能力

- 支持 `i18n`
  - 当前语言：`en`、`zh-CN`
- 支持三种主题模式
  - `custom`
  - `light`
  - `dark`
- 默认主题模式：`custom`
- 主次分明的新 UI
  - 主画布负责输入与执行
  - 右侧侧栏负责模型、动作、语言主题和历史

## 当前功能

- 全局热键打开完整助手窗口
- 全局热键打开快速建议窗口
- 从当前前台应用抓取选中文本
- 抓取失败时回退到剪贴板或最近输入
- 使用远程 OpenAI 兼容模型执行改写 / 总结 / 翻译
- 管理远程模型连接
  - 新建
  - 编辑
  - 删除
  - 测试连接
  - 拉取模型列表
  - 设为当前生效模型
- 历史记录保存与恢复
- 建议窗口支持键盘优先交互
  - `Enter` 接受
  - `Tab` / `ArrowDown` 切换下一条
  - `ArrowUp` 切换上一条
  - `Esc` 关闭
  - `Ctrl + Enter` 打开完整助手
- 回填结果到原应用
- 剪贴板自动恢复
- 根据前台应用类型推断默认建议动作
- 记住上一次使用的助手动作和建议动作
- 支持保守型自动建议触发

## 快速了解系统结构

### 前端结构

前端只有两个主页面入口：

- [src/App.vue](./src/App.vue)
  - 完整助手窗口
  - 负责输入、动作选择、结果展示、历史记录、模型选择、语言主题切换
- [src/SuggestionApp.vue](./src/SuggestionApp.vue)
  - 快速建议窗口
  - 负责紧凑建议流和键盘交互

### 前端辅助模块

- [src/main.ts](./src/main.ts)
  - 根据当前 Tauri 窗口 label 选择挂载 `App.vue` 或 `SuggestionApp.vue`
- [src/components/ModelConfigModal.vue](./src/components/ModelConfigModal.vue)
  - 模型配置管理弹层
- [src/composables/useI18n.ts](./src/composables/useI18n.ts)
  - 语言状态、持久化、消息切换
- [src/composables/useTheme.ts](./src/composables/useTheme.ts)
  - 主题模式切换和持久化
- [src/composables/useWindowTitle.ts](./src/composables/useWindowTitle.ts)
  - 同步浏览器标题和 Tauri 窗口标题
- [src/i18n/messages.ts](./src/i18n/messages.ts)
  - 全量文案
- [src/styles.css](./src/styles.css)
  - 全局视觉样式、布局、响应式、主题变量
- [src/types](./src/types)
  - 前后端交互用的 TS 类型定义
- [src/utils](./src/utils)
  - 状态消息和文本格式化辅助函数

### Rust / Tauri 结构

- [src-tauri/src/main.rs](./src-tauri/src/main.rs)
  - 应用入口
  - Tauri command 注册
  - 两个窗口的打开/关闭与事件流
  - 热键回调入口
- [src-tauri/src/hotkey.rs](./src-tauri/src/hotkey.rs)
  - Windows 全局热键监听
- [src-tauri/src/clipboard.rs](./src-tauri/src/clipboard.rs)
  - 剪贴板读取、写入、恢复、粘贴相关逻辑
- [src-tauri/src/app_context.rs](./src-tauri/src/app_context.rs)
  - 识别前台应用信息
- [src-tauri/src/model_config.rs](./src-tauri/src/model_config.rs)
  - 模型配置读写、校验、激活逻辑
- [src-tauri/src/remote_models.rs](./src-tauri/src/remote_models.rs)
  - 测试远程模型连接、拉取模型列表
- [src-tauri/src/persistence.rs](./src-tauri/src/persistence.rs)
  - 设置、历史、动作状态、本地存储
- [src-tauri/src/ai](./src-tauri/src/ai)
  - 动作执行、提示词拼装、结果结构

## 前后端边界

前端通过 Tauri commands 调用后端能力。当前主要 commands 包括：

- `get_app_bootstrap`
- `get_model_configs`
- `get_active_model_config`
- `create_model_config`
- `update_model_config`
- `delete_model_config`
- `set_active_model_config`
- `test_model_config`
- `fetch_models_for_config`
- `get_history`
- `clear_history`
- `list_actions`
- `get_suggestion_actions`
- `run_action`
- `run_suggestion_action`
- `copy_result`
- `paste_result`
- `accept_suggestion`
- `open_assistant_window`
- `open_suggestion_window`
- `close_window`
- `close_suggestion_window`
- `get_foreground_app_info`

前端如果要新增功能，通常先判断是否已有 command 可复用；没有的话，再从 [src-tauri/src/main.rs](./src-tauri/src/main.rs) 往下补能力。

## 动作配置

### 完整助手动作

文件：

- [src-tauri/src/actions.json](./src-tauri/src/actions.json)

当前默认动作：

- `Make Formal`
- `Make Casual`
- `Summarize`
- `Translate to English`

### 快速建议动作

文件：

- [src-tauri/src/suggestion_actions.json](./src-tauri/src/suggestion_actions.json)

当前默认动作：

- `Continue`
- `Make Shorter`
- `Make Professional`
- `Suggest Reply`

### 应用规则

文件：

- [src-tauri/src/app_rules.json](./src-tauri/src/app_rules.json)

当前会基于前台应用的 `exe 名称` 和 `窗口标题关键字` 做简单归类，例如：

- 邮件类应用默认倾向 `reply`
- 聊天类应用默认倾向 `reply`
- 编辑器 / IDE 默认倾向 `continue`
- 浏览器默认倾向 `continue`

## 本地数据与配置文件

应用标识：

- `com.demo.clawinput`

### 配置目录

- 配置目录：`%APPDATA%\com.demo.clawinput\`
- 数据目录：`%LOCALAPPDATA%\com.demo.clawinput\`

### 当前会写入的文件

- 设置：`%APPDATA%\com.demo.clawinput\settings.json`
- 模型配置：`%APPDATA%\com.demo.clawinput\model_configs.json`
- 历史记录：`%LOCALAPPDATA%\com.demo.clawinput\history.json`
- 助手状态：`%LOCALAPPDATA%\com.demo.clawinput\assistant-state.json`

### settings.json

当前支持字段：

```json
{
  "provider": "mock",
  "model": "gpt-4o-mini",
  "timeout_ms": 15000,
  "max_results": 3,
  "restore_clipboard": true,
  "remember_last_action": true,
  "suggestion_auto_trigger": false,
  "suggestion_pause_ms": 1600
}
```

字段说明：

- `provider`
  - 当前历史兼容字段，默认 `mock`
  - 真正的远程连接以 `model_configs.json` 为主
- `model`
  - 默认模型名，作为早期兼容字段存在
- `timeout_ms`
  - 远程请求超时
- `max_results`
  - 返回结果上限
- `restore_clipboard`
  - 是否自动恢复原剪贴板
- `remember_last_action`
  - 是否记住上次动作
- `suggestion_auto_trigger`
  - 是否启用保守型自动建议
- `suggestion_pause_ms`
  - 自动建议的停顿判定时间

### 环境变量

后端会读取以下环境变量作为默认值来源：

- `CLAWINPUT_PROVIDER`
- `OPENAI_MODEL`
- `CLAWINPUT_TIMEOUT_MS`
- `OPENAI_TIMEOUT_MS`
- `CLAWINPUT_MAX_RESULTS`
- `OPENAI_MAX_RESULTS`
- `CLAWINPUT_RESTORE_CLIPBOARD`
- `CLAWINPUT_REMEMBER_LAST_ACTION`
- `CLAWINPUT_SUGGESTION_AUTO_TRIGGER`
- `CLAWINPUT_SUGGESTION_PAUSE_MS`

## 窗口配置

配置文件：

- [src-tauri/tauri.conf.json](./src-tauri/tauri.conf.json)

当前窗口：

- `main`
  - 完整助手窗口
  - 无边框
  - 置顶
  - 默认隐藏
  - 可调整大小
- `suggestion`
  - 紧凑建议窗口
  - 无边框
  - 置顶
  - 默认隐藏
  - 固定更小尺寸

## 当前项目目录

```text
MvpTsfIme/
|-- index.html
|-- package.json
|-- pnpm-lock.yaml
|-- tsconfig.json
|-- uno.config.ts
|-- vite.config.ts
|-- src/
|   |-- App.vue
|   |-- SuggestionApp.vue
|   |-- main.ts
|   |-- styles.css
|   |-- env.d.ts
|   |-- components/
|   |   `-- ModelConfigModal.vue
|   |-- composables/
|   |   |-- useI18n.ts
|   |   |-- useTheme.ts
|   |   `-- useWindowTitle.ts
|   |-- i18n/
|   |   `-- messages.ts
|   |-- theme/
|   |   `-- theme.ts
|   |-- types/
|   |   |-- assistant.ts
|   |   |-- model.ts
|   |   `-- suggestion.ts
|   `-- utils/
|       |-- status.ts
|       `-- text.ts
`-- src-tauri/
    |-- Cargo.toml
    |-- build.rs
    |-- tauri.conf.json
    |-- capabilities/
    |   `-- default.json
    `-- src/
        |-- actions.json
        |-- app_context.rs
        |-- app_rules.json
        |-- clipboard.rs
        |-- hotkey.rs
        |-- main.rs
        |-- model_config.rs
        |-- persistence.rs
        |-- remote_models.rs
        |-- suggestion_actions.json
        `-- ai/
```

## 本地开发

### 安装依赖

```powershell
cd D:\code\ai\demo\MvpTsfIme
pnpm install
```

### 前端开发

```powershell
pnpm dev
```

### Tauri 联调

```powershell
pnpm tauri:dev
```

### 前端构建

```powershell
pnpm build
```

### Rust 检查

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
```

### 桌面构建

```powershell
pnpm tauri:build
```

## 手动测试流程

### Assistant Mode

1. 聚焦任意其他 Windows 应用
2. 选中一段文本
3. 按 `Alt + Space`
4. 在完整助手中选择动作
5. 点击主执行按钮
6. 选择 `Copy` 或 `Replace`

### Suggestion Mode

1. 聚焦任意其他 Windows 应用
2. 选中文本，或确保剪贴板中有可用文本
3. 按 `Alt + ]`
4. 等待建议窗口弹出
5. 使用 `Tab` / `ArrowDown` / `ArrowUp` 切换
6. 按 `Enter` 接受回填

### 从建议模式跳转完整助手

1. 打开 Suggestion Mode
2. 按 `Ctrl + Enter`
3. 确认完整助手用相同文本打开

## 后续开发常见入口

### 想改 UI

优先看这些文件：

- [src/App.vue](./src/App.vue)
- [src/SuggestionApp.vue](./src/SuggestionApp.vue)
- [src/components/ModelConfigModal.vue](./src/components/ModelConfigModal.vue)
- [src/styles.css](./src/styles.css)

### 想改文案 / i18n

优先看这些文件：

- [src/i18n/messages.ts](./src/i18n/messages.ts)
- [src/composables/useI18n.ts](./src/composables/useI18n.ts)

### 想改主题

优先看这些文件：

- [src/theme/theme.ts](./src/theme/theme.ts)
- [src/composables/useTheme.ts](./src/composables/useTheme.ts)
- [src/styles.css](./src/styles.css)

### 想新增或修改动作

优先看这些文件：

- [src-tauri/src/actions.json](./src-tauri/src/actions.json)
- [src-tauri/src/suggestion_actions.json](./src-tauri/src/suggestion_actions.json)
- [src-tauri/src/ai](./src-tauri/src/ai)

### 想接入新的模型供应方或远程接口逻辑

优先看这些文件：

- [src-tauri/src/model_config.rs](./src-tauri/src/model_config.rs)
- [src-tauri/src/remote_models.rs](./src-tauri/src/remote_models.rs)
- [src-tauri/src/main.rs](./src-tauri/src/main.rs)

### 想修改热键或自动建议逻辑

优先看这些文件：

- [src-tauri/src/hotkey.rs](./src-tauri/src/hotkey.rs)
- [src-tauri/src/main.rs](./src-tauri/src/main.rs)
- [src-tauri/src/persistence.rs](./src-tauri/src/persistence.rs)

### 想调整抓取 / 回填 / 剪贴板恢复

优先看这些文件：

- [src-tauri/src/clipboard.rs](./src-tauri/src/clipboard.rs)
- [src-tauri/src/app_context.rs](./src-tauri/src/app_context.rs)
- [src-tauri/src/main.rs](./src-tauri/src/main.rs)

## 现阶段限制

- 仅支持 Windows
- 当前不是 IME，也没有接入 TSF
- 文本抓取依赖选中内容和剪贴板回退，不是深度控件级读取
- 自动建议是保守策略，默认关闭
- `Alt + ]` 在某些非标准键盘布局下可能不稳定
- 浏览器富文本、复杂编辑器仍然主要依赖启发式判断

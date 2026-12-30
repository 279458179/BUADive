# BUA Dive 中文版（简体中文二次开发）

> 基于 [279458179/BUADive](https://github.com/279458179/BUADive) 的二次开发分支：把一款英文优先的 Windows 语音 / 文字桌面操控代理，改造成**开箱即用的简体中文应用**，并对标 OpenAI Codex 的 **SkyDive**（实时语音 / 文字操控电脑的交互形态）。

---

## 一、这个版本改了什么

| 模块 | 原版 | 中文版 |
| --- | --- | --- |
| 界面语言 | 仅英文 | **简体中文 / English 一键切换**：`ui_language = auto / zh-CN / en`，`auto` 跟随 Windows 系统语言；设置 → Execution 里有「界面语言」三选一（跟随系统 / 简体中文 / English），点击立即生效 |
| 界面文案 | 英文硬编码 | 新增 `crates/buadive-core/src/i18n.rs` + `i18n_zh.rs`（约 480 条人工翻译），`buadive-app` 24 个界面文件 390+ 处文案通过 `tr()` 实时查表 |
| 中文字体 | Inter 不含汉字，回退依赖韩文字体 | `typography.rs` 新增 `han_fallback`：微软雅黑（含粗体）→ 黑体 → 宋体 → 防误渲染校验（`中`/`文` 字形存在才采用）；macOS 用苹方 / 华文黑体，Linux 用 Noto CJK / 文泉驿 |
| 中文指令理解 | 仅英 / 印尼 / 罗 / 法 / 俄 / 阿 / 丹 | 新增 `crates/buadive-core/src/chinese.rs`（约 1100 行 + 15 组单测）：全角转半角、去客套/语气词、常见指令短语、滚动方向与幅度、打开 / 切换 / 回到动词、120+ 中文应用与网站别名、URL 直通、确认与拒绝回答、破坏性操作判定、表单字段判定 |
| 语音识别（ASR） | 默认 Cohere 2 Nano（14 语种） | 中文界面默认切到 **Qwen3-ASR 0.6B**（中文 + 52 种语言/方言），设置里仍可自由切换任意模型 |
| 语音朗读（TTS） | 仅英文 Piper `en_US-lessac-low` | 新增中文 Piper 音色 **`zh_CN-huayan-medium`**（22.05 kHz，SHA-256 校验），回复含汉字自动选中文音色；内置流式线性重采样 22050→16000 Hz，不改播放链路；中文回复按句号 / 逗号自动切成短行，首包更快 |
| 实时语音路由 | 按英文空格分词、英文唤醒词 | `steerer.rs` / `audience.rs` 中文逐字分词（“打开计算器”→ 5 个可调度词）、中文标点断句、唤醒词 `嘿 Dive / 嗨 Dive / 你好 Dive / 小 Dive`、中文旁话过滤（“他说打开 XXX” 不会打断任务）、空转等待与提前触发规则 |
| 自我控制指令 | “stop listening / hide notch …” | “停止监听 / 关掉麦克风 / 隐藏刘海 / 收起浮窗 / 隐藏回复 / 安静点 / 打开窗口”，支持“停止监听并隐藏刘海”这类连说，且“停止监听音乐”“隐藏笔记”不会误触发 |
| 系统提示词 | 纯英文规则 | 中文界面自动追加 `CHINESE_REPLY_RULE`：思考与回答统一简体中文，工具名 / JSON 键 / 屏幕元素名保持原样，中文应用名（微信、记事本、画图、设置…）映射到屏幕元素，口述内容逐字输入不翻译，发送 / 支付 / 删除等后果操作只在最终确认时执行 |
| 计划守卫 / 流式解析 | 英文按钮标签 | “发送 / 发布 / 支付 / 删除 / 提交”等中文标签同样识别为有后果操作；“置于底层 / 下移一层”等不算 |

更细的改动清单见 [`docs/zh-CN/中文适配说明.md`](docs/zh-CN/中文适配说明.md)。

---

## 二、对标 Codex SkyDive

SkyDive 的核心体验是：**用实时语音或文字直接指挥电脑，语音流式进入、界面流式响应、随时可以打断**。BUA Dive 的中文版在 Windows 桌面把这条链路完整跑通：

| 能力 | SkyDive 式体验 | BUA Dive 中文版的做法 |
| --- | --- | --- |
| 实时语音入口 | 持续听、流式转写 | 麦克风 + Silero VAD + Qwen3-ASR，边说你边看到识别中的指令 |
| 边听边做 | 不等到整句说完才行动 | `IncrementalWordSteerer` 每 ~3 个词（中文按字）就尝试触发；“打开计算器”这种完整指令说完立即执行 |
| 随时打断 / 改口 | “等等”“不对，改成…” | 中文“停 / 等等 / 算了 / 减去 / 改成 / 把它变成…”映射为 Stop / Hold / 纠错，新指令覆盖旧计划 |
| 说话只给模型听 | 旁人说话不误触发 | 唤醒词（嘿 Dive / 你好 Dive）+ 中文旁话识别，未点名时只显示不执行 |
| 可见的反馈 | 屏幕上的实时状态 | 刘海（Notch）浮窗实时显示识别文字、思考、执行步骤，全部中文化；TTS 用普通话朗读最终结果 |
| 风险操作兜底 | 确认后才执行 | “发送 / 发布 / 支付 / 删除 / 清空 / 卸载”等有后果操作在最终确认前不提前点击，中文“好的 / 可以 / 取消 / 不行”可确认或否决 |

---

## 三、系统要求

- **Windows 10 / 11 x64**（主目标平台；macOS / Linux 可编译但未针对中文做本机验证）
- 构建：Rust 1.85+（edition 2024，实测 1.99.1）+ Visual Studio Build Tools 2022（MSVC v143 + Windows SDK）
- 运行：无额外依赖，首次使用语音 / 朗读时在设置里下载对应模型

---

## 四、本机构建与安装（Windows）

```powershell
# 1. 克隆
git clone https://github.com/279458179/BUADive.git
cd BUADive

# 2. 构建中文版（release）
cargo build --release --locked -p buadive-app
# 产物：target\release\buadive.exe

# 3. 运行单元测试（core / voice 已全部通过）
cargo test --locked -p buadive-core
cargo test --locked -p buadive-voice

# 4. 渲染一张界面截图验证中文界面（无需登录）
.\target\release\buadive.exe snap --out zh-ui.png --tab models
```

> 若 Windows 上 `cargo` 编译时 rustc 偶发卡死（调试信息 / 增量编译导致），可关闭二者：
> `$env:RUSTFLAGS="-C debuginfo=0"; $env:CARGO_INCREMENTAL="0"`。

### 语言设置

配置文件（`%LOCALAPPDATA%\BUADive-Computer\config.json` 或设置界面保存的位置）中的字段：

```json
{ "ui_language": "auto" }
```

- `auto`：跟随系统（中文 Windows → 简体中文）
- `zh-CN`：强制简体中文
- `en`：强制英文

也可以在 **设置 → Execution → 界面语言** 里直接点击切换。

### 中文语音模型

| 用途 | 模型 | 说明 |
| --- | --- | --- |
| 语音识别 | Qwen3-ASR-0.6B（`Qwen3-ASR-0.6B-Q4_K_M.gguf`，约 560 MB） | 中文界面默认；设置 → Voice 中可切换 |
| 语音朗读 |`zh_CN-huayan-medium.onnx`（约 60 MB）+ 英文 `en_US-lessac-low.onnx` | 设置 → Voice → 本地朗读，安装时一并校验下载 |

---

## 五、中文指令速查

| 你说 | 本地直接理解（不经过模型） |
| --- | --- |
| 打开计算器 / 请帮我打开记事本 / 启动终端 / 打开画图 | `open calculator / notepad / terminal / paint` |
| 打开微信 / 打开剪映 / 打开谷歌浏览器 | 打开本机应用 |
| 上知乎 / 去淘宝 / 打开哔哩哔哩 / 打开百度 / 打开小红书 / 打开 12306 | 直接打开对应网站 |
| 打开 https://example.com | 原样打开网址 |
| 切到微信 / 切换到知乎 / 回到百度 / 切回哔哩哔哩 | 切换标签 / 窗口，而不是浏览器后退 |
| 往下滚一点 / 往上滚很多 / 滚到底部 / 回到底部 / 滚到顶部 / 下一页 / 上一页 | 滚轮 / Home / End / PageDown |
| 停 / 取消 / 暂停 / 继续 / 算了 / 等等 / 回退 | Stop / Hold / Resume / 撤销 |
| 复制 / 粘贴 / 全选 / 保存 / 刷新页面 / 新建标签页 / 关闭标签页 / 放大一点 / 静音 | 对应快捷键 |
| 隐藏刘海 / 收起浮窗 / 隐藏回复 / 安静点 / 停止监听 / 打开窗口 | 控制 BUA Dive 自身 |
| 好的 / 可以 / 没问题 / 取消 / 不行 | 确认或否决待执行操作 |
| 把它改成红色 / 换成蓝色 / 其实我是说… | 修正上一条指令 |

---

## 六、目录结构（中文适配相关）

```
crates/buadive-core/src/
  chinese.rs      中文指令层（规范化 / 短语 / 动词 / 目标 / 滚动 / 确认 / 后果判定 / 分词）
  i18n.rs         界面语言基础设施（UiLanguage / tr / 系统语言检测）
  i18n_zh.rs      简体中文翻译表
  app_command.rs  自我控制指令（新增中文扫描器）
  config.rs       ui_language 字段；中文默认语音识别模型
crates/buadive-voice/src/
  audience.rs     中文指令 / 旁话 / 唤醒词路由
  steerer.rs      中文分词、中文标点断句、中文唤醒词
crates/buadive-agent/src/
  local.rs        中文网站直达、中文本地指令衔接
  prompt.rs       中文界面回复规则、中文应用关键词
  agenda.rs / plan_guard.rs / task_record.rs  中文控制 / 致谢 / 破坏性操作判定
crates/buadive-app/src/
  install/piper.rs  中文音色 zh_CN-huayan-medium（SHA-256 锁定）
  tts.rs            中文音色选择、分句、22050→16000 重采样
  companion/…       392 处界面文案 tr() 包裹 + 语言切换按钮
  main.rs           启动时初始化界面语言
crates/buadive-cursor/src/
  typography.rs     中文字体回退（微软雅黑等）
docs/zh-CN/中文适配说明.md  详细设计与验证记录
```

---

## 七、已知限制

- 语音识别与朗读的中文效果取决于模型文件是否已下载；未下载时仍可使用文字指令。
- 部分界面文案来自模型 / 服务端返回值（如提供商模型列表），保持原文。
- macOS / Linux 的中文字体回退与中文唤醒词已实现但未在真机验证。
- 原仓库的 MIT 许可与作者署名保留不变。

## 许可

MIT（同上游仓库），见 [LICENSE](LICENSE)。
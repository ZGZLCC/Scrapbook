# 项目约定

## 每次改完代码

- 重新打包两个 Windows 安装包（用户要求每次同步更新安装包）：
  ```bash
  pnpm app:build:viewer
  pnpm app:build:studio
  ```
  产物在 `target/release/bundle/nsis/`。
- macOS 的 dmg 只能在 macOS / GitHub Actions 上构建（`.github/workflows/build.yml`）；本机改完提醒用户走 CI。
